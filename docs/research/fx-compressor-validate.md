# Compressor position, Fast and rate: checked against the ARM and the SHARC oracle

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 (`bank0_CODE.bin`, `bank0_SRAM.bin`, FX and PNO SRAM images), the factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b` (programs Sidechain Whl II, Waits Upright, Big Analog Pluck, Calling Whl, Steam Piano), `tools/arm_bulk_tables.py capture --eeprom` (ARM boot with the program in the Store record), `lle_golden --wav` with `NS4_LLE_BOOT_POOLS=1` (D312), `sharc-fxlive`, `fx_live_native comp`. Numbers and addresses only.
- **Question:** the census lists "compressor position and rate assumed" (117 programs, opt-ins `compressor_first`, `eq_comp_rate`) and "Compressor Fast ignored" (14 programs, opt-in `compressor_response`, D362). What does the firmware do, and which switch is ready to be a default?

## 1. Verdicts

| Switch | Verdict | Evidence | Tag |
|---|---|---|---|
| `compressor_first` (D215) | **Not firmware. Do not make it a default.** | The ARM links the compressor after the amp / EQ stage (s2). The engine order (`mod1, mod2, amp / EQ, compressor, delay, reverb`) is the firmware's | VERIFIED (ARM run, 5 programs) |
| `compressor_response` (D362) | **Ready for default.** No port change needed | File bit gives the ARM's words (s3); port against oracle -110 to -120 dB, against -28 to -31 dB when Fast is ignored (s4) | VERIFIED |
| `eq_comp_rate` | **Ready for the frame rate.** Flip is in PR 1284 | The stage runs at `F` ([dsp-frame-rate](dsp-frame-rate.md)); `fx::amp_tone` tests hold the matched release within 4 % of the bare gain computer at `F`. **Corrected 2026-12-24:** the compressor is not called once per frame, see s5 | VERIFIED rate (D1140), no new run here |

## 2. Position: the chain the ARM installs

The ARM does not install stages at recall in a plain harness run ([lle-fx-stage-install](lle-fx-stage-install.md)). Serving the DSP's own slot counts (D312) makes it do so. `tools/fx_stage_order.py` follows each record's link word (FX core 1).

| Program | Chains with a compressor (input bus: stages) |
|---|---|
| Sidechain Whl II | `0xc0470`: AMP_EQ, COMP, DELAY, `0x123798`, `0x1236a0`; `0xc0478`: same |
| Waits Upright | `0xc0470`, `0xc0478`: AMP_EQ, COMP, `0x1211c1` |
| Big Analog Pluck | `0xc0458`, `0xc0460`, `0xc0468`: `0x1238eb`, AMP_EQ, COMP, DELAY, `0x123798` |
| Calling Whl | `0xc0470`: COMP, DELAY, `0x123798` (amp off); `0xc0478`: `0x1238eb`, AMP_EQ, COMP, DELAY, `0x123798` |
| Steam Piano | `0xc0468`: `0x123707`, AMP_EQ, COMP, DELAY, `0x123798`; `0xc0470`: AMP_EQ, COMP, `0x1211c1` |

- AMP_EQ is `0x1231CF`: it calls three routines from slots of its state block (`sharc-disasm FX/core1_sram.bin 0x24639E 0x246404`). The slots hold the tone stack (`0x124D68` / `0x124E0B`), the clean drive `0x12500A` and the null stub. So EQ, drive, compressor is the order, as in the engine.
- In all chains: compressor after AMP_EQ, before the delay. `0x1238eb` and `0x123707` run before the amp (modulation; names not assigned here).
- Limits: v1.66 only; the pool placement of D312 puts rows in chain heads (link order inside a chain is the firmware's); organ chips were not loaded, so the organ unit chain was not read.

**A:25.** The floor that motivated `compressor_first` ([treble-excess-by-engine](treble-excess-by-engine.md) s4) stays real and **unexplained**: the firmware order is the one that shows it. Moving the compressor removes it, but that is not what the instrument does.

## 3. Fast: file bit to DSP words

Boot with each program, last ARM write per compressor row of FX core 1 (`c[-0x20]`, `c[-0x1E]`):

| Row `I1` | Unit | Fast bit 0 | Fast bit 1 (seen in) |
|---|---|---|---|
| `0xB0168`, `0xB0180`, `0xB0198` | synth A, B, C | `0x3DD10AC8`, `0x39F18800` | `0x3CBA9680`, `0x3B16D300` (Big Analog Pluck) |
| `0xB01B0` | piano A | same | same (Waits Upright, Steam Piano) |
| `0xB01C8` | piano B | same | same (Calling Whl) |

- Every row with the bit set got the Fast words and every row without it got the default words (5 programs). The words equal `fw_map::CMP_RESPONSE_*`. Tag: VERIFIED.
- The unit of each row is read from which file block has the bit (EMPIRICAL mapping, consistent across the 5 programs).
- Value 1 releases about 5 times faster per block (`2.3e-3` against `4.6e-4`), which matches the manual's "Fast mode (quicker recovery)" (p.52). The attack coefficient of value 1 is smaller (`0.0228` against `0.1021`).
- The same recalls show `c[-0x1C] = 1 + 5.72 (v/127)^2` and `c[-0x1B] = -36 v/127` for the file amounts (for example Waits Upright, `v = 51`).

## 4. Oracle nulls

`tools/fx_compressor_row.py chain FX/core1_sram.bin SCRIPT` (1 s noise, row 0). `SCRIPT` is the `fx_core1.script` of a boot; with `--fast` it is the boot of Big Analog Pluck (row 0 = synth A, Fast).

| `kCmpAmt` | Fast off: null dB | Fast words, port `--comp-fast` | Fast words, port ignoring Fast (today) |
|---|---|---|---|
| 32 | -108.2 | -120.4 (level 0.0 dB) | -31.4 (level +0.69 dB) |
| 64 | -104.9 | -115.6 (0.0) | -28.2 (+0.51) |
| 127 | -101.9 | -110.3 (0.0) | -29.5 (+0.50) |

## 5. Call rate: the port's envelope runs at half speed (D1421)

Added 2026-12-24.

| Fact | Evidence | Tag |
|---|---|---|
| The routine reads 4 frames at DM offsets 0, 2, `M3`, `M4` of its input, takes one peak, moves the level, excess and makeup words **once**, and writes the 4 positions | `sharc-disasm FX/core1_sram.bin 0x240C60 0x240D60`; `fx/fw_compressor.rs` (bit exact against the oracle) | VERIFIED |
| The ARM writes `M3 = 4`, `M4 = 6` on the three synth rows and `M3 = 0`, `M4 = 2` on the two piano rows, both FX cores | `c[-0x13]`, `c[-0x12]` of rows `0xB0168` to `0xB01C8` in the boot scripts `fx_core1.script`, `fx_core2.script` (`tools/arm_bulk_tables.py capture`) | VERIFIED |
| So a synth call covers 4 frames and a piano call 2 | follows: a piano row reads frames 0 and 1 only | VERIFIED |
| Each installed compressor record is called once per pass: with the chain the ARM installs (two compressor records, `0xB0198` synth and `0xB01B0` piano), one pass calls `0x120630` twice | `fx_stage_order.py --script`, then `sharc-fxlive --calls-at 0x120630` (s Reproduce) | VERIFIED |
| The dispatcher makes 21,701 passes a second | [fx-mod1-pass-calls](fx-mod1-pass-calls.md) (D197), [fx-mod-call-rate](fx-mod-call-rate.md) s2 | VERIFIED |

The port calls once per 4 engine frames: 12,000 times a second at 48 kHz, 10,850 with `eq_comp_rate`. The smoothed level, gain and makeup therefore move at about half the firmware speed:

| Word | Per call | Firmware time constant | Port, `eq_comp_rate` |
|---|---|---|---|
| release `4.607e-4` | level and excess | 100 ms | 200 ms |
| attack `0.102071` | excess | 0.45 ms | 0.90 ms |

`--fx-compressor-call-rate` (`FirmwareFx::compressor_call_rate`, off by default until D1588, s6) calls once per 2 engine frames, presenting them twice as the piano row's offsets do. With `eq_comp_rate` that is exactly 21,701 calls a second; without it, 24,000 at 48 kHz (`fs / F` high, as every FX stage). Latency goes from 4 to 2 frames. For synth units the two engine frames stand for the unit's four `2 F` samples (ASSUMED; the peak differs only by what lies between the frames). Tests: `fx::fw_stage`. Not scored against hardware: no clip with an audible layer compressor exists.

## 6. Default flip (D1588, 2026-12-26)

The switch is on by default; `--legacy-compressor-call-rate` opts out. Re-run of the oracle chain on the same day (`tools/fx_compressor_row.py chain`, firmware words): null -108.2, -104.9 and -101.9 dB at `kCmpAmt` 32, 64 and 127, level difference 0.0 dB.

### The synth row at the engine rate

The synth row reads 4 samples at `2 F`; the engine has 2 frames at `F`. Gain of the row (oracle) fed every second sample, held twice, against the row fed all of them, `kCmpAmt` 127; "half rate" is the row stepped once per 4 engine frames (the previous default).

| Signal | Call rate rms / max dB | Half rate rms / max dB |
|---|---|---|
| noise to 5 kHz | 0.08 / 0.21 | 1.61 / 4.53 |
| noise to 20 kHz | 0.55 / 2.53 | 1.34 / 3.92 |
| sine 220 Hz | 0.005 / 0.06 | 0.90 / 2.67 |
| sine 1 kHz | 0.02 / 0.09 | 0.89 / 2.64 |
| sine 5 kHz | 0.05 / 0.21 | 0.82 / 2.65 |
| sine 10 kHz | 0.06 / 0.17 | 0.75 / 2.61 |
| sine 15 kHz | 0.08 / 0.24 | 0.77 / 2.58 |

VERIFIED within those figures (`tools/fx_compressor_synth_rate.py`).

## Implications

- `compressor_response` can join the default. It changes the 14 factory programs that set Fast.
- `compressor_first` should never join the default. Its D215 reading of the position is refuted.
- The engine's compressor position is now `VERIFIED`.

## Follow-ups

1. Find the source of the A:25 floor with the compressor in its firmware position.
2. The second detector of the right channel (`c[-0x18]`) is PR 1266.
3. With Compressor GLOBAL on, read which rows the ARM installs: the engine copies one layer's settings to seven compressors (s5 does not change that).

## Reproduce

```bash
python tools/arm_bulk_tables.py capture CODE SRAM --eeprom PROGRAM.eeprom --out target/bulk_P   # arm_program_load.build_image
cp target/bulk_P/boot_log.jsonl DIR/; cp PROGRAM.eeprom DIR/arm/eeprom-organ.bin
NS4_LLE_BOOT_POOLS=1 lle_golden --dir DIR --scenario pno-key --ticks 1500 --write --pins /tmp/pins --wav DIR/wav
python tools/fx_stage_order.py DIR/wav/pno-key_1500 --script fx1.script
sharc-fxlive FX/core1_sram.bin --core 1 --passes 3200 --lead 3000 --script-flat fx1.script --calls-at 0x120630
python tools/fx_compressor_row.py chain FX/core1_sram.bin target/bulk_P/fx_core1.script --fast
```
