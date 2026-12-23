# A:18 Shoreline Whl missing kick: the filter envelope sweep

- **Checked:** 2026-12-23
- **Sources (local, never committed):** `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (`Program/Bank A/Shoreline Whl.ns4p`, `Boxxx.ns4p`); OS v1.66 ARM and ORG core 2 images; committed transcription [data/piano_events_z0UQuhlwkWI.json](data/piano_events_z0UQuhlwkWI.json). The hardware video `z0UQuhlwkWI` (A:18 from 202 s to 226 s) could **not** be fetched (YouTube bot check), so no number here is measured against hardware audio.
- **Question:** the owner reports that A:18 lacks the kick the hardware plays (the link points at 192 s, inside A:17; A:18 starts at 202 s).

## 1. Cause

| Fact | Value | Tag |
|---|---|---|
| Kick source | Synth layer A: noise stage into Ladder24, cutoff knob 0, resonance 1.0, filter envelope amount 0.59, arpeggiator UP at a Master Clock half note (1.11 s at 108 BPM) | VERIFIED (program decode, `arp_trace`) |
| Default envelope sweep | `2^(amount * 8 * level)`: 96 semitones at full amount | code |
| Firmware envelope sweep | 127 semitones at full amount (D200, D236) | VERIFIED (oracle, `fw_cutoff_env.rs`) |
| Solo layer A peak, default / firmware sweep | -41.5 / -21.3 dBFS | EMPIRICAL (engine render, key 36, velocity 90) |
| First step, default / firmware sweep, rms of 40 ms | -48.6 / -28.9 dBFS; the firmware one falls from about 105 Hz to 19 Hz | EMPIRICAL |
| Full mix, keys 48 60 64 67 held | RMS 0.0637 to 0.0659; 40 to 200 Hz at the arp steps up by 0.8 to 8.6 dB | EMPIRICAL |
| A:28 Boxxx solo layer A with the firmware sweep | peak -14.2 to -12.9 dBFS, same 37 Hz low peak | EMPIRICAL |

384 factory programs (`program_sweep <backup> --notes 60,64,67`, with and without the flag): 42 renders differ, 32 by more than 0.01 dB RMS, 2 by more than 1 dB (`Dramatic Opening` +3.05, `J3 Soul Lead` +1.27), no NaN or Inf, no newly clipping or newly silent render (EMPIRICAL).

The missing oscillator constant and ladder pole of the Boxxx kick (D363) are already default and apply here.

## 2. Why the firmware law is not the default

D223 and D327: the law on **every** filter type fails D22 (`synth_lead` 0.64 to 3.40, `synth_silkpad` 1.69 to 4.41, `synth_horizon` 1.43 to 3.19). None of the programs of those three clips has a Ladder24 layer (checked by decoding them). The clips with a Ladder24 layer and envelope amount above 0 are `synth_80s`, `synth_leaky` and `organ_pipe` (layer B); in [data/firmware_laws_guard.json](data/firmware_laws_guard.json) the full law moves them by -0.04, +0.04 and +0.01. That file predates D363, so these three numbers are stale, and D363 reports `sci_fi_80s` 1.66 and `leaky_stabs` 1.68 with the law on the newer default.

The clips disagree with a law that equals the oracle, so other parts of the default must compensate:

| Default divergence from the firmware | Evidence |
|---|---|
| 96 instead of 127 semitones of filter envelope | D200, D236 (VERIFIED) |
| Stale envelope rate tables, up to 2.56 times too fast | D237 (VERIFIED) |
| Cutoff factors per wave row and filter type (0.8 to 4.4) that the firmware does not have | D236, `p_type.rs` (EMPIRICAL) |
| Clip note lists are unreliable | owner remark in D363 |

Removing only the factors does not fix it (D236: `lead` and `pad` stay worse). The full cause for LP12 / LP24 is **not found**.

## 3. An oracle run that did not help

`tools/synth_e2e_oracle.py` on Smooth Lead, Silk Pad and Leaky Stabs II: the recall stream replayed into the oracle does not carry the program's filter words. Steady `R` (`DM 0xC2925`) is 277 Hz for both Smooth Lead (native 370 Hz) and Silk Pad (294 Hz), 9.6 kHz for Leaky (2500 Hz), and the resonance position (`DM 0xC2926`) is the neutral 64.00 in all three. The filter gain it prints (oracle +6.0 and +3.9 dB, native -0.4 and -1.3 dB) compares different filter settings and is **not** evidence. [synth-rows-unison](synth-rows-unison.md) used the same harness for its filter gap; whether that gap has the same confound was not checked.

## 4. Firmware validation of the envelope depth

`tools/synth_env_trace.py` injects the program's cutoff, envelope knobs and envelope amount into the ORG core 2 oracle and reports the cutoff index (knob semitones) of **layer A only**; this is the harness that section 3 lacked. Rows: [data/shoreline-env-law-oracle.csv](data/shoreline-env-law-oracle.csv). Shoreline: firmware peak 75.0, 96 semitone law 57.0, firmware law 75.3.

The 34 rows are the programs that the switch changes and whose layer A is Ladder24 with a non zero envelope amount (of 49 factory programs with a Ladder24 layer that uses the envelope; layers B and C were not traced).

| Result | Programs |
|---|---|
| Conclusive (oracle filter envelope reached its peak) | 19: firmware law within 1 semitone of the oracle peak in 15, within 3 in 17; closer than the 96 semitone law in 19; the 96 semitone law within 3 in none |
| Inconclusive (envelope did not reach its peak in the harness) | 12: firmware law closer in 2, so these do not support the law |
| Not run (no key 60 voice words in the capture) | 3: `Boxxx`, `Gravity Pattern`, `Dramatic Opening` |

So the depth is supported on part of the affected set, not on all of it. Outliers among the conclusive rows: `Patch Fields` -8.6 (96 law -14.9), `Scream Lead AT` -5.6 (-7.1). The cause of the inconclusive runs is not diagnosed.

Commands (local firmware, never committed; OS v1.66 unpacked in `target/fw_unpacked`):

```bash
C=target/fw_unpacked
python tools/ns4_dsp_images.py $C/bank0_CODE.bin --out target/DSP
python tools/ns4_dsp_ldr.py target/DSP/dsp_image_2_ORG.bin --sram target/DSP/ORG
uv run --with unicorn --with capstone python tools/arm_screens.py boot $C/bank0_CODE.bin $C/bank0_SRAM.bin --out target/oled/state.bin
uv run --with unicorn --with capstone python tools/arm_store.py store $C/bank0_CODE.bin $C/bank0_SRAM.bin --state target/oled/state.bin --name "Studio Grand" --out target/oled/eeprom.bin
cargo build --release -p nord-sharc --bin sharc-sys -p nord-tools --bin synth_env_native
# per program ($P = factory_programs/Program/Bank A/Shoreline Whl.ns4p, from `ns4 backup --extract`)
uv run --with unicorn --with capstone python tools/arm_dsp_capture.py one $C/bank0_CODE.bin $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin --out target/arm_dsp_all "$P"
uv run --with numpy python tools/synth_env_trace.py report target/arm_dsp_all/Bank_A__Shoreline_Whl.txt.gz "$P" --sharc-sys target/release/sharc-sys --image target/DSP/ORG/core2_sram.bin --native target/release/synth_env_native --workdir target/synth_env
```

Not matched: after the decay the oracle filter envelope holds at 0.5 on Shoreline (cutoff index 37.5) while the engine decays to 0 (the D210 sustain law of the oracle). Since D1380 `--synth-fw-adr-law` does not apply it: the full emulated machine shows no floor on a filter envelope ([synth-filter-env-floor](synth-filter-env-floor.md)); Shoreline itself is not re-run there.

## Implications

- The envelope law on Ladder24 layers is the default (owner, chat 2026-12-23: flip if validated against the firmware). `--legacy-synth-fw-env-law-ladder` restores the 96 semitone sweep.
- Every non Ladder24 layer renders bit for bit as before.
- D22, as reported on pull request 1302 (head `0fdf8ed9` against `611d7ca8`; not run by this note's author, who had no clip audio): 17 clip mean 3.5047 to 3.5006, `sci_fi_80s` 1.88 to 1.66, `leaky_stabs` 1.47 to 1.62 (worse), no other clip changes. None of the Audible Genius clips uses a Ladder24 filter with an envelope. Decision: [D1302](../decisions/D1302-ladder24-filter-envelope-sweeps-127-semitones.md).

## Follow-ups

1. Explain the `leaky_stabs` loss (1.47 to 1.62).
2. Diagnose the 12 inconclusive and 3 failed oracle runs.
3. The D210 decay sustain 0.5, then the LP12 / LP24 gap (OQ57).
4. Check the filter words of the `synth-rows-unison` oracle runs.

Re-run on main `9920ba88a` (2026-12-23): `program_sweep --notes 60,64,67`, default against `--legacy-synth-fw-env-law-ladder`: 384 programs, 42 differ, 32 by more than 0.01 dB RMS, 2 by more than 1 dB (`Dramatic Opening` +3.05, `J3 Soul Lead` +1.27), no NaN or Inf, no new clipping or silence. With the opt-out, `ns4 render-patch` of those 42 (notes 48 60 67, 2 s) writes WAV files byte identical to a main build.

## Same defect elsewhere (factory programs, layers with the filter on and a non zero envelope amount)

| Filter model | Layers | Programs | Envelope sweep in the default |
|---|---|---|---|
| Ladder24 | 64 | 49 | 127 semitones (this change) |
| Lp12 | 184 | 112 | still 96 |
| Lp24 | 110 | 93 | still 96 |
| HighPass | 11 | 9 | still 96 |
| BandPass | 14 | 11 | still 96 |

200 programs have at least one non Ladder24 layer on the 96 semitone sweep (count from `program_sweep` program decodes, VERIFIED decode). Whether each is audibly wrong is not measured: those filters carry the EMPIRICAL cutoff factors fitted on top of the short sweep (section 2). Also open: the stale envelope rate tables (D237) and the decay sustain 0.5 (D210).
