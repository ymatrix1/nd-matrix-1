# Piano layer B against the LLE: the layer bus of the two-layer programs

- **Checked:** 2026-12-23
- **Sources (local, never committed):** factory bank v1.66 (`.ns4b`), the v1.66 ARM and SMP images, `sharc-live`; `tools/piano_layer_bus.py`, `crates/nord-tools/src/bin/piano_layer_dry.rs`.
- **Question:** Does the second piano layer differ in level or audio between the firmware and the native engine, in the programs with two piano layers?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Result

**No. Layer B has no level or audio behaviour of its own, so nothing is ported.** With one sound and one set of settings, the emulated firmware writes the same bytes to the layer B bus as to the layer A bus, and the native engine renders the same bytes on both layers.

| Item | Result | Tag |
|---|---|---|
| Factory programs with both piano layers enabled | 36. At key 60, 33 sound on both sides. Coral Whl and Stereo AnaStr II have both pianos outside the recalled scene. Chord N Melody sounds below its split (key 48) | VERIFIED (run, s3) |
| LLE: layer B on bus `0x9405A` against the same settings on layer A, bus `0x9404E` (the control) | Byte identical: 33 of 33 runs with sound at key 60, and Chord N Melody at key 48 | VERIFIED (run, s3) |
| Native: layer B against the control | Byte identical, same runs | VERIFIED (run, s3) |
| Is the control a real comparison? | Layer A with its own settings reads another `LLE - native` gap than the control in all 33 sounding programs | VERIFIED (run, s3) |
| Programs with a layer B specific difference | **0** | VERIFIED |
| `gap(B) - gap(A)`, each layer with its own sound | Median +1.31 dB, range -5.05 to +10.11 dB, past 1 dB in 26 of 33. It comes from the two sounds and settings, not from the layer (the control) | EMPIRICAL |

## 2. Method

For each program, three copies with one piano layer enabled (checksum refreshed):

| Run | Settings played | LLE bus | Native layer |
|---|---|---|---|
| `a` | layer A | `0x9404E` | `piano_a` |
| `b` | layer B | `0x9405A` | `piano_b` |
| `m` | layer B's 12 byte settings block copied into layer A's slot | `0x9404E` | `piano_a` |

One key at velocity 100 is held for 6,500 ARM ticks (12,298 SMP frames). The level is the RMS from 0.0875 to 0.2375 s after onset (`smp_bus_levels.py`). The native side is the layer's voices before the fader and the FX, at 43,402.34 Hz (D211). Both sides have fixed scales, so only differences between gaps are read.

## 3. Reproduce

The programs, the EEPROM image and the SMP image are local files made from vendor data and stay out of git.

```bash
M=target/fw_unpacked; W=target/layer-bus; B=".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b"
unzip -q "$B" 'Program/*' -d $W/bank
uv run --with unicorn --with capstone python tools/arm_screens.py boot $M/bank0_CODE.bin $M/bank0_SRAM.bin --out $W/state.bin
uv run --with unicorn --with capstone python tools/arm_store.py store $M/bank0_CODE.bin $M/bank0_SRAM.bin --state $W/state.bin --name "Studio Grand" --out $W/eeprom.bin
python tools/ns4_dsp_images.py $M/bank0_CODE.bin --out $W/img
python tools/ns4_dsp_raw.py $W/img/dsp_image_4_SMP.bin --sram $W/smp.bin
cargo build --release -p nord-sharc --bin sharc-live
cargo build --release -p nord-tools --bin piano_layer_dry
uv run --with unicorn --with capstone python tools/piano_layer_bus.py --programs $W/bank/Program \
    --ns4b "$B" --fw-dir $M --eeprom $W/eeprom.bin --smp $W/smp.bin --out $W/out
```

About 2 minutes per run and 108 runs; a repeat runs only what is missing or whose program, key, renderer or image changed. The tool prints both comparisons, in how many programs the control differs from layer A, the spread of `LLE - native`, the byte identity counts (runs with sound only) and the programs not measured. For Chord N Melody add `--only "Chord N Melody" --note 48` and another `--out`.

## 4. Not covered

- Each run plays one layer alone (the emulator's flash stub serves one piano sound per run), so nothing the two layers would share (voice allocation, polyphony) is tested.
- One key, one velocity, no pedal and no release voice.
- What comes after the bus: the layer fader ([piano-layer-law-chain](piano-layer-law-chain.md), D281) and the two piano FX chains.

## Implications

- The open item "piano layer B of the two-layer programs" is closed for level and voice audio ([D1370](../decisions/D1370-piano-layer-b-needs-no-model-of-its-own.md)).
- A separate matter affects both layers: `LLE - native` over the 66 sounding `a` and `b` runs spans -16.98 to +1.38 dB (median -9.96). The fixed scales explain a constant, not a spread. It follows the sound and its settings. The cause is not identified here; it belongs to the piano level model.

## Follow-ups

1. Rank the `LLE - native` gap by sound and setting (timbre, dyn comp, category) to find what the spread follows. The part that follows the sound is found: muted extra voice and harpsichord `X >> 2` ([piano-sound-level](piano-sound-level.md)). The part that follows program settings is open.
2. A run with both layers sounding, once the flash stub serves two sounds.
