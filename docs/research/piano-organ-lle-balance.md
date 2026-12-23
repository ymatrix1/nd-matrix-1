# Piano against organ on one scale: the FX1 piano words ported, three acoustic sounds and Vox meet the LLE

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 update (container at `0x79CB30`, fnv1a64 `5fd75f195e3671be` reproduced), factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, `tools/lle_piano_organ_balance.py` (new), `lle_engine_run --fx-routing firmware`, `lle_golden --scenario smp-key`, `ns4 render-patch`. Numbers only: [piano-organ-lle-balance.json](data/piano-organ-lle-balance.json). No hardware clip, no audio committed.
- **Question:** with the organ path settled ([organ-fx1-bus](organ-fx1-bus.md)), does the native core read piano against organ as the firmware does, and if not, which stage is missing?

Tags per `.agents/rules/provenance-in-code.md`. No default changed. Decision: [D1367](../decisions/D1367-piano-fx1-bus-words-are-opt-in.md).

## 1. Short answer

| # | Finding | Tag |
|---|---|---|
| 1 | **The native core had no FX1 piano word.** A run of the real SMP image (`Velvet Grand`, firmware routing) reads FX1 bus `DM(0xC0470)` over the SMP transmit word at 2.850 = `1.14 x 2.5`; bus `0xC0478` (layer B) stays 0. | VERIFIED (run, peak ratio 0.001955 / 0.000686) |
| 2 | **Ported opt-in: `--firmware-piano-fx1`** (turns on `--firmware-piano-chain`). Default render bit identical. | VERIFIED (tests) |
| 3 | **Piano: native minus LLE is +0.42 dB** (sd 0.09; 3 programs x velocity 64, 100, 127). Without the word it is -8.68 dB, and the default scale is +7.90 dB (sd 0.32). The 9.10 dB step is the word itself; the independent part of the check is the 0.42 dB between the native voice and the SMP bus. It holds for these three acoustic sounds (timbre off), not for every piano sound (s5.1). | EMPIRICAL (n = 9) |
| 4 | **Vox: `--organ-level chain` equals the LLE** (-0.04 and +0.06 dB, 2 programs), so Vox against piano is within 0.6 dB with both opt-ins. The defaults read Vox 0.5 to 1.5 dB under the LLE balance. | EMPIRICAL (n = 2) |
| 5 | **B3 and Pipe: native `chain` is 5.3 to 7.6 dB under the LLE lane** (2 B3 and 4 Pipe programs, table s3), so the opt-in pair puts those organs 5.9 to 7.5 dB low against the piano (mean per engine, s3). On the two Pipe1 programs every listed harmonic is off by -5.9 to -6.9 dB, the low ones by -6.8: it looks like a missing scalar, not a timbre. No firmware word for it is identified here, so nothing is changed. | EMPIRICAL |
| 6 | Farfisa: +7.85 dB (n = 1), the known register gap ([organ-farfisa-register-words](organ-farfisa-register-words.md)). | EMPIRICAL |
| 7 | **The golden harness host level of a piano is about 2.7 dB high.** Its `assumed` SMP port writes layer A into both FX1 pair buses (`0xC0470` and `0xC0478` read -0.537 and -0.528; output `0xC2862` -0.732, 1.36 times bus A). The `LLE host` figures of [piano-oq20-lle-velocities](piano-oq20-lle-velocities.md) carry it. | VERIFIED (DM dump), EMPIRICAL (dB) |

## 2. Method

| Side | LLE | Native |
|---|---|---|
| Piano | SMP bus tap (`ring = bus * 2^-29`) x `1.14 x 2.5` x 0.1866 x 2: composed, not read at the FX1 output (finding 7) | `ns4 render-patch` with the factory `.npno`, programs with every FX off (`Felt Upright`, `Velvet Grand`, `White Grand`) |
| Organ | `lle_engine_run --fx-routing firmware`, host x 2, `--cc 1000:4:127` (swell full), organ-only copy, organ FX off, note at tick 2,000 of 12,000 | the same copy, `--organ-level default` and `chain` |

Level: mono mix, RMS over 0.0875 to 0.2375 s after the first sound, note 60 (organ velocity 100). Organ programs: every factory program with an organ layer in scene I and the rotary off (11). Rotary programs are left out because this route does not run the rotary stage.

`--firmware-piano-fx1` acts on piano layers that play an `.npno` sound on the chain: not on the built-in tone or SFZ instruments, and not with `--piano-smp-ring`, whose ring unit is read before FX1. It multiplies the whole layer output, the engine's pedal noise included (the hardware noise is a sample on the same bus; its native level is not matched).

## 3. Organ, native minus LLE (dB)

| Program | Engine | LLE DAC (dBFS) | default | chain |
|---|---|---|---|---|
| Vintage Vox J3 | Vox | -37.83 | +6.77 | -0.04 |
| Door Knob | Vox | -38.78 | +6.87 | +0.06 |
| B3 Old Forest | B3 | -27.02 | +4.57 | -6.58 |
| Vibra-Spin Whl | B3 | -39.05 | +3.58 | -7.57 |
| Rehearsal Pipes | Pipe1 | -35.24 | +4.34 | -6.80 |
| 90s Organ | Pipe1 | -44.54 | +4.35 | -6.79 |
| Space Drama II | Pipe2 | -38.60 | +5.87 | -5.27 |
| Cathedral Pipes | Pipe2 | -31.68 | +5.52 | -5.62 |
| Tiny Transistor | Farfisa | -25.14 | +7.85 | +7.85 |

`Wormhole Organ` and `Nox Split` are silent at note 60 on both sides (not scored).

Balance error, native (organ - piano) minus LLE (organ - piano), mean over all pairs (dB):

| Engine | default + default | chain + chain | chain + chain with FX1 |
|---|---|---|---|
| Vox | -1.1 | +8.7 | **-0.4** |
| B3 | -3.8 | +1.6 | -7.5 |
| Pipe1 | -3.6 | +1.9 | -7.2 |
| Pipe2 | -2.2 | +3.2 | -5.9 |
| Farfisa | -0.1 | +16.5 | +7.4 |

`chain + chain` looks close for B3 and Pipe only because two errors of opposite sign cancel (organ -6 dB, piano -9 dB).

## 4. Factory programs affected by the opt-in

155 of 384 programs sound a piano layer in scene I (272 in scene I or II). The flag changes their piano level only; with the flag off nothing changes.

## 5. Placement

The engine applies the word next to the layer fader, after the layer's FX rack. The firmware applies it at the FX core 1 input, before its FX stages (ASSUMED equivalent for linear stages only). The default master compressor sees the higher level.

### 5.1 Sound dependence of the piano voice level (not covered here)

[piano-layer-b-bus](piano-layer-b-bus.md) (PR #1370) reads `LLE - native` at the SMP bus, before the fader and the FX, over 66 runs of the two-layer programs: -16.98 to +1.38 dB, median -9.96, following the sound and its settings, the same on both layers. The FX1 word is one constant behind every piano voice, so it is not the cause and does not change that spread. It does limit finding 3: other sounds can read several dB from the three measured here. The cause is open, in the piano voice level model.

## 6. What a recording would settle

One organ note (Vox, B3 with rotary stopped, Pipe) and one piano note on the hardware, same session, digital USB capture, stated velocity, layer faders at full, swell pedal at full, master volume position noted, all FX and rotary off. It fixes the absolute level and the analog output stage, which no firmware run gives (OQ86).

## 7. Reproduce

### 7.1 Tables of s1 to s4

Images as in [golden-audio](golden-audio.md) s2, `SY` and `SMP` from `ns4_dsp_raw.py --sram DIR/<name>/core1_sram.bin`, `eeprom.bin` from `arm_screens.py boot` then `arm_store.py store`.

```bash
cargo build --release -p nord-core --bin ns4 -p nord-tools --bins
uv run --with unicorn --with numpy python tools/lle_piano_organ_balance.py --bin target/release \
  --images target/lle/img --unpacked target/fw_unpacked --eeprom target/oled/eeprom.bin \
  --backup ".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b" --work target/lle/balance \
  --json docs/research/data/piano-organ-lle-balance.json
```

The JSON also holds `chain_harmonics` per organ row (native `chain` minus LLE per harmonic of note 60, finding 5) and `programs_with_a_piano_layer` (s4: 155 of 384 in scene I, 272 in I or II).

### 7.2 The FX1 word on a real SMP run (finding 1)

`target/lle/w/<name>` is a world as `world()` of the tool builds it, with `arm/eeprom.bin` of the factory program. The four `--dsp-message` words reopen the SMP post stage gates, which the ARM's settle job closes ([golden-audio](golden-audio.md) s22; ASSUMED stand-in). The voice sounds for only 4 ticks in this route, so the reading is a peak ratio.

```bash
G=""; for a in 9403E 94042 94046 9404A; do G="$G --dsp-message 1500:1:4:0x$a:0x3F800000"; done
./target/release/lle_engine_run --dir target/lle/w/velvet --ticks 10000 --runs 1 --note-on 2000:60:100 \
  --keep-boot-ports --volume 127 --fx-reverb off --fx-routing firmware \
  --library ".reference/npno/Velvet Grand Med 6.1.npno" $G \
  --probe smp:0xB2000:40 --probe fx1:0xc0470:2 --probe fx1:0xc0478:2
# peaks: smp 0.000686, fx1:0xc0470 0.001955 (ratio 2.850), fx1:0xc0478 0.000000
```

### 7.3 The golden host level (finding 7)

```bash
NS4_LLE_DM_DUMP=fx1:c0470:2,fx1:c0478:2,fx1:c2862:2 ./target/release/lle_golden \
  --dir target/lle/w/astoria --scenario smp-key --ticks 2500 --pins target/lle/w/pins.txt --write
# first words: bf0995bf (-0.5374), bf07313d (-0.5281), bf3b778c (-0.7323)
# 20 log10(0.7323 / 0.5374) = 2.69 dB
```

## Implications

- The piano side of the piano / organ balance is closed against the LLE, opt-in.
- What is left of the balance is on the organ side, per engine: B3 and Pipe (a scalar), Farfisa (register words), rotary programs (not measured).
- No default flips: a flip needs B3 and Pipe fixed first and the owner's approval (D22).

## Follow-ups

1. Find the Pipe scalar (-6.8 dB Pipe1, -5.3 to -5.6 dB Pipe2) in the lane: the native unit weight `UNIT_WEIGHT` against the words the ARM posts.
2. Measure rotary programs with the rotary stage running in the firmware route.
3. Fix the golden harness `assumed` SMP port, or read its piano level at the bus tap only.
