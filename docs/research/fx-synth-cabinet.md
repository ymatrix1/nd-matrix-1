# Synth units' amp cabinet (routine `0x122B1D`)

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 and v1.68 update files; FX core 1 flat SRAM image and boot script (`tools/arm_bulk_tables.py capture`); the Amp type captures of synth, organ and piano units (`tools/fx_clients.py --slot Amp --units <n> --types-only`). Tools: `tools/fx_synth_cabinet.py` (tests `tools/tests/test_fx_synth_cabinet.py`), `sharc-fx` with `--pre` and `--fir-accel`.
- **Question:** what does the cabinet the synth units install do, and does the native cabinet (measured on the organ unit) stand for it?

Tags follow `.agents/rules/provenance-in-code.md`. `F = 43,402.34375` Hz is the DSP frame rate.

## 1. Answer

No. The synth units run another routine, with other words, at `2F` ([fx-unit-rates](fx-unit-rates.md)). Per channel:

```
y[n] = sum_{k < 130} fir[k] x[n - k] + g * H(x)[n - d]
```

`H` is twelve biquads in series. There is no added latency and no cross feed. At the same frequency in Hz the synth cabinet is about **6 dB louder** than the organ and piano one (s3).

| Cabinet | Types | `d` (frames at `2F`) | Non-zero FIR words |
|---|---|---|---|
| Twin | 1, 2 | 114 | lags 0 to 113 |
| JC | 3, 4 | 114 | lags 0 to 113 |
| Small | 5, 6 | 121 | lags 0 to 122 |

`d = -c[-2] / 2`. The "second buffer" of [fx-type-map](fx-type-map.md) s10 is the same channel's own input `d` frames ago, not another signal. The routine computes lags 64 to 129 on the SHARC+ FIR0 accelerator (13-word TCBs, one ring shared by both FX cores) and the rest in software.

The same code is the organ unit's Leslie cabinet row (`0x1237F8`), with Leslie words. That row is ported in `fx/fw_leslie_callee.rs` and is not touched here.

## 2. Verification (VERIFIED)

```bash
python -I tools/fx_synth_cabinet.py verify target/FX/core1_sram.bin target/bulk/fx_core1.script target/amp_u0.csv
```

The routine runs with its real context, after the FX core 1 pass block of each pass, 400 calls of 4 frames. Error is the largest difference over the largest output sample.

| Types | Signal | Equation against oracle | Oracle against itself, input scaled by 3 |
|---|---|---|---|
| 1, 2 (Twin) | impulse / noise | -58.2 / -50.6 dB | -49.2 / -45.6 dB |
| 3, 4 (JC) | impulse / noise | -121.1 / -116.2 dB | -130.2 / -123.1 dB |
| 5, 6 (Small) | impulse / noise | -115.4 / -108.6 dB | -116.3 / -107.0 dB |

The Twin figures are the routine's own rounding: the oracle differs more from itself than the equation differs from it. The other channel stays exactly zero.

Words in the ARM image, against the type switch:

```bash
python -I tools/fx_synth_cabinet.py check target/amp_u0.csv target/fw_unpacked/bank0_CODE.bin
```

Bank (60 words), FIR head and gain are word equal for all six types. Synth unit 1 gets the same words at its own addresses. v1.68 holds them at other offsets (tables `+0x3A0`, gains `+0x54`), and the loader finds them by content hash and by the pointers beside the gains.

## 3. Level and shape against the organ and piano cabinet

```bash
python -I tools/fx_synth_cabinet.py compare target/amp_u0.csv
```

Synth over organ, dB at the same Hz:

| Hz | 60 | 100 | 250 | 500 | 1k | 2k | 3k | 4k | 6k | 8k | 10k | 12k | 15k |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Twin | +1.4 | +2.2 | +6.0 | +5.7 | +6.4 | +5.1 | +5.8 | +5.6 | +5.9 | +6.6 | +1.2 | +5.8 | +10.0 |
| JC | +5.6 | +4.9 | +6.6 | +4.2 | +5.3 | +6.9 | +6.4 | +4.5 | +1.0 | +7.1 | +5.4 | +5.2 | +5.3 |
| Small | +2.0 | +3.1 | +6.1 | +6.1 | +6.3 | +5.2 | +6.0 | +6.5 | +5.6 | +5.8 | +5.8 | +6.0 | +6.1 |

The drive sections of the synth unit (its own words, at `2F`) give the organ sections' response at the same Hz within 0.4 dB for types 1 to 5, with the same drive scalars, so the 6 dB comes from the cabinet. Type 6 differs above 8 kHz (15 kHz: -20 against -28 dB). EMPIRICAL: computed from the captured words, not run in the oracle.

**No level word in the amp type messages takes it back** (2026-12-24). The type switch of synth unit 0 and piano unit 4 (`fx_clients.py --slot Amp --units 0` / `4`, `--types-only`) sends the same ten drive scalars (synth `DM 0xC1ACD`, `0xC1AD5..0xC1AE1`; piano `DM 0xC1C11`, `0xC1C19..0xC1C25`: 0.28, -0.63, 0.63, -0.63, 0.62, 0.5557, 0.62, -0.48, 0.2982, 0.6). The other words that differ are biquad banks, FIR taps, the cabinet gain and routine or state pointers. A later stage that is the same with the amp on and off cannot change the amp-on against amp-off level. VERIFIED for the words; the level through the installed chain is s6. No recording exists.

## 4. Into the engine (ASSUMED step)

The engine runs the amp stage at `F`. When the update file is read, the `2F` impulse response is band limited by a windowed sinc half band and every second sample kept, 400 taps, run by the existing convolver. How the firmware itself returns from `2F` to `F` is not traced, so the ideal band limit is ASSUMED.

| Band | Largest error against the `2F` response |
|---|---|
| 60 Hz to 12 kHz | 0.12 dB (JC) |
| 12 to 18 kHz | 0.4 dB, in a JC notch at 14.2 kHz that is 62 dB under the peak; 0.26 dB for Twin at 18 kHz |

Test: `fx::fw_synth_cab::tests::with_an_update_file_the_real_cabinets_keep_their_response_at_f` (runs when `NS4_WAVE_TABLES` is set).

## 5. What else was open in the task

| Item | State |
|---|---|
| JC and Small cabinets of the organ and piano units | Already ported and default on (`fx/fw_cabinet_taps.rs`, [fx-type-map](fx-type-map.md) s10) |
| Leslie processor `0x1256AD` and its cabinet calls | Already ported word for word (`fx/fw_leslie*.rs`, [fx-leslie](fx-leslie.md)) |
| Leslie ring advance between calls, feed, level | Open: hardware behaviour that no image states ([fx-leslie](fx-leslie.md)) |

## 6. Level through the installed chain (end to end)

Added 2026-12-24.

The program `J3 Soul Lead` recalled by the ARM with its FX stages installed (`lle_golden` with `NS4_LLE_BOOT_POOLS=1`) puts `0x123798`, AMP_EQ, COMP, DELAY and a reverb on the synth A bus of FX core 1. `tools/fx_synth_cab_chain.py` runs that state in `sharc-fxlive --fir-accel` with a sine (amplitude 0.05) on the synth A input, and reads the bus after the pass, with the cabinet slot as installed or on the null stub:

| Hz | installed - no amp | cabinet through the chain | cabinet computed from its words |
|---|---|---|---|
| 250 | 12.07 | -6.33 | -6.74 |
| 1000 | 17.88 | -0.94 | -0.90 |
| 3000 | 19.75 | 0.92 | 0.87 |

(dB, VERIFIED run, one program, one cabinet: type 5 / 6 by its delay of 121.)

**No later stage takes the cabinet's gain back**: the whole chain passes it, so the synth cabinet's 6 dB over the organ and piano one (s3) is the firmware's level. The 0.4 dB at 250 Hz is not explained; the drive ahead of the cabinet is nonlinear and was not ruled out.

Limits: on the chip core 2 kicks the accelerator for both cores; here core 1's six channels are kicked in the same pass of eight (ASSUMED stand-in, as s2). The level is read on the bus, ahead of the master stage, which is common to amp on and off. The `2F` to `F` step of the port (s4) stays ASSUMED. No hardware recording.

```bash
python tools/arm_bulk_tables.py capture CODE SRAM --eeprom PROGRAM.eeprom --out target/bulk_P   # arm_program_load.build_image
# DIR: FX/, PNO/ and arm/bank0_{CODE,SRAM}.bin of the LLE image directory, then this program:
cp target/bulk_P/boot_log.jsonl DIR/; cp PROGRAM.eeprom DIR/arm/eeprom-organ.bin
NS4_LLE_BOOT_POOLS=1 lle_golden --dir DIR --scenario pno-key --ticks 1500 --write --pins /tmp/pins --wav DIR/wav
python tools/fx_stage_order.py DIR/wav/pno-key_1500 --script fx1.script
python tools/fx_synth_cab_chain.py FX/core1_sram.bin fx1.script --work /tmp/cab
```

## 7. The FIR0 kick under the LLE engine (`NS4_LLE_FX_FIR`)

The engine runs the two FX cores as separate chips with private memories and peripherals, so the shared FIR0 needed three pieces (`crates/nord-lle/src/fx_fir.rs`):

| Piece | Finding | Model |
|---|---|---|
| The chain | Core 1 writes `FIR0_CHNPTR` (`0x0A0B08F4`) once; core 2 writes `FIR0_CTL1 = 0x117`. Each core's last TCB (`DM(0xB0D15)`) points at the other core's head. | Core 2's kick is recorded (`FirAccel::deferred`) and run after its pass over both memories; the two link words are written before the run. |
| Core 2's gate | Core 2 (`0x2425CC..0x2425EE`) waits until `DM(0x282C0504) & 7 == DM(0xB0141) - 1`, then copies the peer word into `DM(0xB0141)` and kicks when `peer & 7 == 0`. `0x282C0504` is core 1's `DM(0xB0141)`, which counts 8 down to 1. | Before each core 2 pass core 1's counter is presented at the window address and core 2's own copy is set to `(peer & 7) + 1`. |
| The stand-in | `FxPeer` cycles 0, then 1..7, so `peer & 7 == 0` happens only on pass 0 and the chain ran once. | Switched off for `fx2` under the model. |

Measured (`lle_golden`, `pno-key`, 1,500 ticks, `NS4_LLE_BOOT_POOLS=1`, J3 Soul Lead world): **85 chain runs, 32,640 output samples** with the model; 1 chain run with the real counter left to the stand-in. The engine's outputs stay silent on this scenario in both cases (no FX input), so the FIR's audio is **not** compared here; section 6 covers the cabinet level through the standalone chain. At the time of that run the threaded and tiered buses ran no device hook.

Since D1744 `lle_engine_run` runs the model by default when both FX cores are loaded (`NS4_LLE_FX_FIR=0` opts out), with any number of DSP threads: the hook ties FX core 2 to FX core 1 only. `lle_golden` stays opt-in ([lle-fx-defaults](lle-fx-defaults.md) s2).

```
NS4_LLE_FX_FIR=1 NS4_LLE_BOOT_POOLS=1 lle_golden --dir DIR --scenario pno-key --ticks 1500 --write --pins OUT
```

## Implications

- `--fx-synth-cab` (`FirmwareFx::synth_cab`, opt-in) gives the synth layers this cabinet. It needs `NS4_WAVE_TABLES`. Default audio is unchanged. Where the switch is set without the parser and no file is usable, the synth layers keep the organ and piano cabinet and `Stage4Engine::synth_cab_missing` reports it. A warning is printed once on the setup paths only; `apply_exact` (standalone, plugin) does not warn, so a host must read the query.
- Turning it on by default raises synth layers with an amp by about 6 dB. That is the firmware's level (s6); it still needs guard numbers and the owner's approval (D22).
- The piano units install routine A and get the organ unit's cabinet words (VERIFIED, [fx-type-map](fx-type-map.md) s10), so the organ response stands for piano layers.

## Follow-ups

1. A recording of a synth layer with an amp, to confirm the level.
2. Done (s6): the installed chain passes the cabinet's gain. Left: the other two cabinets through the chain.
3. The type 6 drive sections above 8 kHz.
4. The `2F` to `F` step in the firmware mix.

## 8. What a default flip would change: guard and factory renders

Checked 2026-12-28, OS v1.66, `NS4_WAVE_TABLES` set, with the switch on by default on a branch. The switch stays opt-in ([D1985](../decisions/D1985-synth-amp-cabinet-default.md)).

| Set | Result |
|---|---|
| D22 guard: the 24 factory programs of `emu_vs_hw_segments.json` (they include the Part A programs of the 17 synth clips), `ns4 render-patch --notes 48,60,67 --frames 144000 --hold 96000`, off against on | 24 of 24 byte identical (EMPIRICAL) |
| 384 factory programs, `optin_sweep` (4 notes, 96,000 frames), off against on | 7 renders change, 6 by more than 0.5 dB RMS; no new clip, silence, NaN or panic (EMPIRICAL) |

| Program | RMS change dB | Peak (linear) |
|---|---:|---|
| `J3 Soul Lead` | +5.86 | 0.179 to 0.347 |
| `Texas Nights J3` | +4.95 | 0.471 to 0.691 |
| `Vintage Strings` | +4.67 | 0.133 to 0.231 |
| `Vibra-Spin Whl` | +4.41 | 0.285 to 0.498 |
| `Jazz Guitar II` | +4.00 | 0.515 to 0.783 |
| `OD Rock Bass` | +1.04 | 0.174 to 0.206 |
| `Silent Upright` | +0.08 | 0.305 to 0.308 |

The guard's scores against the hardware video were not recomputed: the video could not be downloaded in that session. They cannot move for a program whose render does not change. The guard renders here use a fixed chord, not the notes of the video; no guard program stores a synth layer the cabinet acts on, so the notes do not matter (ASSUMED for amp types moved during a performance).

The 17 synth clips' lesson clips (`ag_synth`) set no amp type and are not affected.
