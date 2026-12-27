# The sample DSP's IIR accelerator in the LLE, and the piano filters compared with it

- **Checked:** 2026-12-23 (OS v1.66, release build)
- **Sources (local, never committed):** OS v1.66 update (container `0x79CB30`, fnv1a64 `5fd75f195e3671be`), the SMP image `target/golden/SMP/core1_sram.bin`, the factory backup (`Clavinet D6  6.1.npno`, `EGrand 3 Sml 6.1.npno` (class 1), `EP1 Deep Timbre Lrg 6.1.npno` (class 2), programs `Classic Wah Clav` and `Bounce Clav`). Public: "ADSP-214xx SHARC Processor Hardware Reference" (HRM) rev. 0.3, sections "IIR Accelerator TCB" (p. 2-17), "IIR Accelerator" (p. 6-55..6-72), registers (p. A-87..A-93, A-293). analog.com refused the session proxy, so the copy read is the bdtic.com mirror. Earlier: [piano-timbre-gain](piano-timbre-gain.md) s7, [smp-bus-tap](smp-bus-tap.md), [lle-smp-census](lle-smp-census.md).
- **Question:** the piano rocker filters run on an accelerator the LLE did not model, so the native port had no audio comparison. Does a model of it give the firmware's filtered audio, and how far is the native filter from it?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Result

| Item | Result | Tag |
|---|---|---|
| Model | `nord_sharc::core::periph::iir_accel`, opt-in (`NS4_LLE_IIR_ACCEL=1`, `--iir-accel`) | unit tests |
| SMP firmware on the model | Programs it as the HRM describes (s3) and runs one window per audio interrupt | EMPIRICAL (runs of s5) |
| LLE output against the ROM row, ARM's own messages | `Classic Wah Clav` (stored `kEq` 2): the output equals the cascade of row `0x11` applied to the filter input, relative RMS error 2.0e-6 | EMPIRICAL |
| 16 filter modes, LLE against the ROM row | Clav `0, 1, 4, 5, 8, 9, 0xC, 0xF`, generic `0x10..0x12`, Electric `0x13..0x17`: difference of the responses at most 0.013 dB (100 Hz to 8 kHz) | EMPIRICAL, rows fed as s4 |
| Native filter against the LLE, at 43,402 Hz | median at most 0.0023 dB, maximum at most 0.032 dB | EMPIRICAL |
| Native filter against the LLE, at 48,000 Hz | median at most 0.003 dB, maximum 0.52 dB (`0xF`; 0.32 dB `0xC`; 0.16 dB `0x10`; at most 0.06 dB the other 13) | EMPIRICAL |

What this does **not** prove: the accelerator model is written from the manual and from how this firmware uses it, not measured on silicon. Agreement of LLE and native says both run the same difference equation on the ARM's words. It is not a hardware recording. There is no keyboard.

## 2. The descriptors

Ring of 8 descriptors of 13 words from DM `0xB2313` (`CPIIR = 0x3231F`, written by the boot code at PC `0x1C11EC..`; the value is a 19 bit offset from `0x80000`). Read in the HRM's order (lowest address first: `CPIIR, CCIIR, CMIIR, CIIIR, OBIIR, OCIIR, OMIIR, OIIIR, IBIIR, ICIIR, IMIIR, IIIIR, IIRCTL2`; the chain pointer names the highest word) the ring closes on itself:

| Channel | Coefficient buffer | Input | Output | `IIRCTL2` | `CCIIR` |
|---|---|---|---|---|---|
| layer `l`, copy `c` (0 left, 1 right) | `0xB2073 + 0xA8 l + 0x54 c` | `0xB2033 + 2l + c` | `0xB2053 + 2l + c` | `0xB` (12 biquads, window 1) | `0x2A` |

The ARM's boot stream writes the coefficient buffers (up to `0xB2312`) and never the descriptors.

## 3. How the SMP interrupt drives it

| PC (SMP) | Access | Meaning |
|---|---|---|
| `0x1C11EC..F8` | `CPIIR = 0x3231F`, `IIRCTL1 \|= 0x10F` | boot: 8 channels, enable, DMA |
| `0x1C08ED` | poll `IIRDMASTAT` bit 6 | wait for "all channels done" of the previous interrupt |
| `0x1C08F6..` | `IIRCTL1 &= ~0x100` | DMA off |
| `0x1C08FC..` | if `DM(0xB2032)`: wait `IIRDMASTAT & 0x11 == 0`, then `IIRCTL1 &= ~0x401` | disable, so the next enable reloads the coefficients |
| `0x1C0A57..` | `IIRCTL1 \|= 0x10F`; if `DM(0xB2031)` (the ARM's update flag): `\|= 0x400`, clear it, set `DM(0xB2032)` | run; save the states on a coefficient update |

So the ARM's new row (states written 0) is preceded by a state save of the old row into the same buffer, and the reload then keeps the filter state. This reading of `IIR_SS` is ASSUMED (s7).

The input words are the layer mix converted from the voice bus (`FLOAT BY -29`), written through `DM(0x9409C) = 0xB2033`. **The bus tap of the golden harness (`DM(0x9404E)`, [smp-bus-tap](smp-bus-tap.md)) reads before the filter.** With the accelerator on, the harness taps `0xB2053` (float words) instead; `NS4_LLE_SMP_TAP=ADDR[,f]` names another pair, for example `B2033,f` for the filter input.

## 4. Which row the LLE plays

In the LLE the ARM computes the mode from the program recall and picks the generic-path mode (`kEq` 2 gives `0x11`), not the Clav mode `4`. The same limit is recorded for the Python harness ([piano-timbre-gain](piano-timbre-gain.md) s2.1); the cause (the recall runs before the harness binds the sound, or the class byte is not visible) is ASSUMED. So the 16 rows were sent to the LLE as messages: `tools/arm_piano_timbre.py messages --mode M` calls the ARM's own request routine `0xC00B29E8` with the mode forced and writes its 185 layer 0 words; `NS4_LLE_DSP_MESSAGES` sends them at ARM tick 300 (tick 800 lands inside the note onset). The DSP code, the descriptors and the accelerator then do the rest.

## 5. Method

One note (60, the `smp-key` scenario, 6,000 ticks, program `Bounce Clav`, stored `kEq` 0), each mode in its own run. The filter does not depend on the sound, so the Clavinet note is the LLE input for all 16 rows. The LLE is deterministic, so the input of one run (`0xB2033`) is the input of all. Response = output spectrum / input spectrum (exact DTFT at 160 log-spaced frequencies, 100 Hz to 8 kHz, both channels summed; frequencies with less than 1e-3 of the peak input are dropped). Native: `piano_filter_native` renders a sound of the matching class twice, through `--firmware-piano-timbre` with the OS file and without the filter (no timbre for the Clavinet; the per-note gain alone for the classes that have one), and the same ratio is taken. `tools/smp_iir_compare.py` writes [smp-iir-clav-compare.csv](data/smp-iir-clav-compare.csv).

| Case | Mode | LLE at 100 / 500 / 1k / 3.2k / 8k Hz (dB) | native 48 kHz, max abs difference |
|---|---|---|---|
| Clav `kEq` 0 | `0x0` | flat | 0.000 |
| Clav `kEq` 1 | `0x1` | -3.9 / -1.5 / -5.9 / -11.3 / -12.3 | 0.007 |
| Clav `kEq` 2 | `0x4` | -2.4 / +4.2 / +6.6 / +3.9 / +2.3 | 0.018 |
| Clav `kEq` 3 | `0x5` | -5.8 / -1.5 / +4.8 / +3.3 / +2.1 | 0.020 |
| Clav `kEq` 4 | `0x8` | -21.0 / -6.9 / -0.5 / +9.5 / +6.1 | 0.040 |
| Clav `kEq` 5 | `0x9` | -5.9 / -15.8 / -5.4 / +7.0 / +4.8 | 0.027 |
| Clav `kEq` 6 | `0xc` | -2.0 / +8.4 / +7.7 / -2.3 / +7.7 | 0.316 |
| Clav `kEq` 7 | `0xf` | -4.3 / -1.8 / +2.9 / -3.1 / +3.7 | 0.520 |
| class 1 `kEq` 1 | `0x10` | +6.0 / +6.0 / +5.7 / -2.9 / -20.1 | 0.162 |
| class 1 `kEq` 2 | `0x11` | +0.3 / +6.0 / +5.9 / +0.8 / +0.1 | 0.005 |
| class 1 `kEq` 3 | `0x12` | +0.0 / +0.1 / +0.2 / +4.2 / +9.9 | 0.057 |
| class 2 `kEq` 1 | `0x13` | +2.0 / +2.0 / +1.9 / -5.3 / -35.9 | 0.007 |
| class 2 `kEq` 2 | `0x14` | +0.1 / +1.4 / +4.7 / +6.6 / +1.2 | 0.007 |
| class 2 `kEq` 3 | `0x15` | +0.1 / +1.6 / +5.5 / +12.5 / +10.5 | 0.009 |
| class 2 `kEq` 4 | `0x16` | -2.6 / -1.9 / +2.6 / +17.3 / +19.0 | 0.052 |
| class 2 `kEq` 5 | `0x17` | +8.4 / -3.8 / -3.6 / +16.4 / +20.6 | 0.041 |

The 48 kHz differences are the native rate conversion (bilinear all-pass substitution from 43,402.34 Hz); at the DSP rate they vanish. Mode `0x19` is unity and `0x18`, `0x1A` are not picked by the native engine, so they are not compared.

## 6. Reproduce

Images, backup extracts and `eeprom.bin` as in [lle-smp-census](lle-smp-census.md) s6. Then:

```bash
B=".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b"; W=target/iirw/Bounce_Clav; mkdir -p $W/arm lle nat
for c in FX ORG PNO SMP SY; do ln -s ../../golden/$c $W/$c; done; cp target/golden/boot_log.jsonl $W/
for f in bank0_CODE.bin bank0_SRAM.bin; do ln -s ../../../golden/arm/$f $W/arm/$f; done
target/release/ns4 backup "$B" --extract "Piano/Clavinet/Clavinet D6  6.1.npno" $W/arm/piano.npno
target/release/ns4 backup "$B" --extract "Program/Bank C/Bounce Clav.ns4p" bounce.ns4p
python tools/make_program_eeprom.py target/golden/arm/eeprom.bin bounce.ns4p $W/arm/eeprom-piano.bin
cp $W/arm/eeprom-piano.bin $W/arm/eeprom-organ.bin; cp $W/arm/eeprom-piano.bin $W/arm/eeprom-sample.bin
run() { env "${@:2}" NS4_LLE_IIR_ACCEL=1 target/release/lle_golden --dir $W --scenario smp-key --ticks 6000 --write --pins $W/pins_$1.txt --wav $W/wav_$1; }
run pre NS4_LLE_SMP_TAP=B2033,f; cp $W/wav_pre/smp-key_6000_smp.wav lle/pre.wav
for m in 0 1 4 5 8 9 12 15 16 17 18 19 20 21 22 23; do
  uv run --with unicorn --with capstone python tools/arm_piano_timbre.py messages target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \
    --cache target/keydown.snap --ns4b "$B" --npno "Piano/Clavinet/Clavinet D6  6.1.npno" --mode $m --tick 300 --out msg_$m.txt
  run m$m NS4_LLE_DSP_MESSAGES=$PWD/msg_$m.txt; cp $W/wav_m$m/smp-key_6000_smp.wav lle/m$m.wav
done
native() { for r in 43402 48000; do NS4_WAVE_TABLES=container.bin target/release/piano_filter_native --npno "$1" --rocker $2 --rate $r \
  --off nat/nat_off_${r}_$3.wav --on nat/nat_on_${r}_$3.wav; done; }
# egrand.npno, ep1.npno: extracted from "Piano/Grand/EGrand 3 Sml 6.1.npno" and "Piano/Electric/EP1 Deep Timbre Lrg 6.1.npno"
for k in 0 1 2 3 4 5 6 7; do native $W/arm/piano.npno $k clav$k; done
for k in 1 2 3; do native egrand.npno $k gen$k; done
for k in 1 2 3 4 5; do native ep1.npno $k ep$k; done
uv run python tools/smp_iir_compare.py --lle lle --native nat --code target/fw_unpacked/bank0_CODE.bin --out docs/research/data/smp-iir-clav-compare.csv
```

The 2.0e-6 of s1 (the ARM's own messages, no injection): the same world for `Program/Bank A/Classic Wah Clav.ns4p`, then

```bash
run pre NS4_LLE_SMP_TAP=B2033,f; run post
uv run python tools/smp_iir_compare.py --code target/fw_unpacked/bank0_CODE.bin \
  --rel $W/wav_pre/smp-key_6000_smp.wav $W/wav_post/smp-key_6000_smp.wav 0x11
```

## 7. Assumed, and what would confirm it

| Assumption | Why plausible | If wrong |
|---|---|---|
| Operation order and rounding inside the MAC (32 bit float, subnormals flushed) | HRM: 32 bit operations give 32 bit results | Differences at the last bits |
| `IIR_SS` saves the states into the `dk2, dk1` words of the coefficient buffer | HRM status bit "Saving Updated Dk State in Internal Memory"; the interrupt waits for it before the reload | Only the transient at a rocker change differs (not compared here) |
| A run finishes inside the register write | The interrupt polls "done" one frame later | Timing only |
| The post stage takes `0xB2053..` as the layer output | Descriptors name them; the post stage was not traced to the sum | The tap would not be what reaches the output |

## 8. The coefficient load length (OQ95, 2026-12-27)

The manual text that would fix the meaning of `CCIIR` was not reachable (analog.com refused or timed out, the mirror served an error page), so the length is inferred from what the firmware itself does.

| Fact | Tag |
|---|---|
| The eight coefficient buffers are `0x54` = 84 words apart (12 sections x 7 words), and the ARM writes sections 1..11 of each layer and copy at stride 7 | VERIFIED (ARM run, s2 and `tools/arm_piano_timbre.py filter`) |
| Every descriptor holds `IIRCTL2 = 0xB` (12 biquads) and `CCIIR = 0x2A` = 42 | VERIFIED (SMP data image) |
| The SMP image has one IIR ring and no other IIR user was seen in the FX images (their 13 word blocks with a count of 66 read as FIR transfers), so `CCIIR` cannot be calibrated on a second descriptor | EMPIRICAL (pattern scan of the data images) |
| Rows `0x16`, `0x17`, `0x18` (class 2 `kEq` 4 and 5, and one more) fill 10, 9 and 8 of the 11 ROM sections | VERIFIED (ROM rows) |

A 42 word load holds the fixed head and ROM sections 0..4. If it wrapped, those would run twice and sections 5..9 would never load. With 42 words and nothing else loaded, sections 6..11 would hold zeros and the output would be silent, which the piano is not. Gain over 30 Hz to 16 kHz (`uv run python tools/smp_iir_compare.py --load-length --code target/fw_unpacked/bank0_CODE.bin`, OS v1.66):

| Mode | ROM sections used | All 84 words, min to max dB | 42 words wrapped, min to max dB |
|---|---:|---|---|
| `0x16` | 10 | -7.0 to +19.0 | -31.1 to +23.0 |
| `0x17` | 9 | -6.0 to +20.8 | -31.4 to +42.0 |
| `0x18` | 8 | -22.3 to +20.7 | -45.5 to +35.1 |

The three rows are built so that later sections undo part of the first five: sections 5 to 8 carry gains of 5.6 to 10.4 where the earlier ones are below 1. Cut at section 4, mode `0x17` rises 20 dB near 100 Hz and falls 16 dB above 3 kHz, then doubles when wrapped. Nobody designs and sends 8 to 10 sections of which 3 to 5 never run.

**Conclusion (EMPIRICAL):** the accelerator loads all 84 words, so the rows with five sections or fewer are not doubled either. This rests on the firmware authors having tuned their filters on the real part. It is not a measurement of the chip: a manual quote or a hardware clip of one rocker setting would make it firmer. Why `CCIIR` holds 42 stays open (a count in 64 bit units would fit; ASSUMED).

## Implications

- The piano filters of the native engine (opt-in `--firmware-piano-timbre`, Clav, generic and Electric) now have an audio comparison: they match the LLE model to 0.52 dB at 48 kHz.
- `Classic Wah Clav` runs row `0x11` in the LLE from the ARM's own messages, with no injection.
- No default changes (D22). Golden pins are unchanged with the accelerator off.

## Follow-ups

1. Why the LLE's ARM picks the generic mode for a class 4 sound (s4).
2. A rocker change during a held note (state save and reload).
3. Section 0 (`[obj + 0x64]`) stays unity in these runs.
