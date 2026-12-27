# Research: the audio clock from the PLL, SPORT and CGU writes of the firmware (frame rate, core clocks, pass period)

- **Checked:** 2026-11-28
- **Sources (local, never committed):** the OS updates v1.66 and v1.68 (`.reference/`, unpacked as in `AGENTS.md` "Local reference data": `target/fw_unpacked`, `target/fw_unpacked168`), their DSP images (`python tools/ns4_dsp_images.py`, `python tools/ns4_dsp_ldr.py --sram`, `python tools/ns4_dsp_raw.py --kernel`), `sharc-sys --census`, `sharc-disasm`, `sharc-run --isa --watch`. **Public:** the ADSP-21483/21486/21487/21488/21489 datasheet, Rev. B, March 2013 (read from a distributor copy: Table 20 "Clock Input", Figure 4 "Core Clock and System Clock Relationship to CLKIN", Table "Ordering Guide"); Analog Devices EE-290 "Managing the Core PLL on SHARC Processors", Rev. 5 (equations 1 to 3, `initPLL_2148x` parameters). Not available: the Nord service manual (not in the repository), the ADSP-214xx and ADSP-2157x hardware references (analog.com refused the session proxy), any converter datasheet (the DAC part is not read from the firmware: [hardware-architecture](hardware-architecture.md) says PCM1791A, [hardware-and-dac-analysis](hardware-and-dac-analysis.md) says CS4392). Earlier notes: [dsp-frame-rate](dsp-frame-rate.md), [arm-tick-timers](arm-tick-timers.md), [org-system-run](org-system-run.md), [sharc-audio-bus](sharc-audio-bus.md), [sharc-lle-realtime](sharc-lle-realtime.md).
- **Question:** What in the firmware fixes the DSP frame rate, the SHARC core clocks and the pass period, and does the assumed real-time budget (43,402.34 Hz, 2 frames per pass, 46.08 us) hold?

Tags follow `.agents/rules/provenance-in-code.md`: **VERIFIED** = reproduced by the command shown, **EMPIRICAL** = read from a listing or run once, **ASSUMED** = reading or placeholder.

## 1. Short answer

| Item | Result | Tag |
|---|---|---|
| Frame rate `F` | **43,402.34375 Hz = 44,444,000 / 1024** stays. The ARM image of v1.66 and v1.68 holds it as the float32 `0x47298A58` in three pool words each (v1.68: `0xC01BF404`, `0xC02221C4`, `0xC027AA28`). No integer or float clock constant (44.444 MHz, 22.222 MHz, 400 MHz, 24.576 MHz, ... 16 candidates) is in the ARM image besides the 24 MHz timer clock | VERIFIED (`python tools/audio_clock.py arm`), as the rate the firmware was written for |
| What programs the audio clock | **No write sets a sample rate.** No SPORT of FX, PNO or ORG has a divider word, the SPORT control words of SMP leave clock and sync external, and the images program only their own core PLL. The DAI routes of SMP and SY1SY2 take clock and sync from pins ([sharc-sru-routes](sharc-sru-routes.md)); no converter set-up over a serial control bus was found (section 11) | VERIFIED (census) for the SPORT dividers, rest open |
| ADSP-2148x PLL (SY1SY2, SMP) | The boot kernel (byte identical in both images and in v1.66 and v1.68) writes `PMCTL` six times and ends with **`PLLM = 18`**, `0x40212`, after two 4,096 cycle lock waits | VERIFIED (`python tools/audio_clock.py pll`) |
| ADSP-2148x core clock | `fCCLK = 2 * PLLM * fINPUT / PLLD` with `fVCO = 2 * PLLM * fINPUT <= 800 MHz` (400 MHz grade) gives `fINPUT <= 22.2222 MHz`. At `fINPUT = 512 F = 22.222 MHz` and `PLLD = 2`: **399.996 MHz = 9,216 cycles per frame** | formulas VERIFIED (datasheet, EE-290), `PLLD = 2` and `INDIV = 0` VERIFIED (`def21489.h` bit table, section 3), the input frequency ASSUMED |
| ADSP-2157x core clock | `CGU0_CTL = 0x1400` (`MSEL = 20`) in all six core images: `CCLK = 20 * CLKIN`; at `CLKIN = 22.222 MHz`: 444.44 MHz = 10,240 cycles per frame | `MSEL` VERIFIED (`python tools/audio_clock.py cgu`), `CLKIN` ASSUMED |
| Frames per pass | **2** for PNO core 1 (output pairs `[L0 R0 L1 R1]`, P4I start). Not decided by the SPORT DMA descriptors alone (section 4). ORG Core2 produces no audio, so 2 stays ASSUMED for it | VERIFIED for PNO core 1 ([pno-full-pass](pno-full-pass.md) s1), ASSUMED elsewhere |
| Pass period | `2 / F = 46.0805 us`. The **46.08 us** of every earlier note is the same number rounded: `2 * 9,216 cycles / 400 MHz`, 10 ppm (0.017 cent) shorter | VERIFIED arithmetic |
| Interrupt and timer periods | The ARM timer is 24 MHz / 1000 = 24 kHz (0.9042 pass per tick, `crates/nord-lle/src/clock.rs`, unchanged). PNO, ORG and FX Core1 load the core timer with `TCOUNT = 0x2400 = 9,216` in every pass (section 5) | VERIFIED (listing), role ASSUMED |
| Oscillator | Not in the firmware. 44.444 MHz (ARM design value) against an exact 400 / 9 MHz differs by 10 ppm, below any crystal tolerance, so the budget cannot tell them apart | ASSUMED |
| Verdict | **The assumed clock stands, within 10 ppm. No consumer changes value** (`BUDGET_CYCLES` 207,360, printed budgets 46.08 us). One stale 48 kHz constant in two ignored benchmarks changes (section 7) | VERIFIED |

## 2. Method

```bash
python tools/audio_clock.py arm  target/fw_unpacked168/bank0_CODE.bin     # and target/fw_unpacked (v1.66)
python tools/audio_clock.py pll  DSP/dsp_image_3_SY1SY2.bin DSP/dsp_image_4_SMP.bin
python tools/audio_clock.py cgu  FX/core1_sram.bin FX/core2_sram.bin PNO/core1_sram.bin PNO/core2_sram.bin ORG/core1_sram.bin ORG/core2_sram.bin
python tools/audio_clock.py chain
```

`DSP/` is `python tools/ns4_dsp_images.py target/fw_unpacked168/bank0_CODE.bin --out DSP`, `FX/`, `PNO/`, `ORG/` the output of `python tools/ns4_dsp_ldr.py DSP/dsp_image_N_X.bin --sram X`. The five DSP images of v1.66 and v1.68 are byte identical (`cmp`), so every DSP result holds for both; the ARM image moved (D257) but the literal scan does not depend on addresses.

## 3. ADSP-2148x PLL (SY1SY2 and SMP): the boot kernel

The first `0x600` bytes of both images are the same ADI SPI-slave boot kernel ([sharc-sy1sy2-smp](sharc-sy1sy2-smp.md) s3). Its reset path (`CALL 0x8C091 (DB)`) programs `PMCTL` (`DM(0x2000)`) before anything else. Replay (`audio_clock.py pll`; each step is `USTAT3 = DM(PMCTL)`, `BIT CLR`, `BIT SET`, `DM(PMCTL) = USTAT3`, then a `DO ... LCNTR = n` wait loop; the ISA listing is from `sharc-run --isa`):

| Write | `BIT CLR` / `BIT SET` | `PMCTL` after | Wait after (CCLK cycles) |
|---:|---|---|---:|
| 0 | `0xC0` / `0x240` | `0x240` | 16 |
| 1 | `0x200` / `0x8100` | `0x8140` | 4,096 |
| 2 | `0x8000` / none | `0x140` | 16 |
| 3 | `0x13F` / `0x8012` | `0x8052` | 4,096 |
| 4 | `0x8000` / none | `0x52` | 16 |
| 5 | `0x1C00C0` / `0x40200` | `0x40212` | 16 |

(Values start from `PMCTL = 0` in the replay; the bits the block never touches, everything outside `0x1C83FF`, keep their reset value.)

| Field | Reading | Tag |
|---|---|---|
| `PLLM` = `PMCTL[5:0]` = **18** | the step with the 4,096 cycle lock wait clears `0x3F` and sets `0x12`; EE-290 gives the multiplier as "0 to 64" | VERIFIED value, field position EMPIRICAL |
| bit 15 = `PLLBP` | set for each 4,096 cycle lock wait (writes 1 and 3) and cleared right after: `PLLBP` "PLL bypass mode indication" of the `PMCTL` block of CCES `def21489.h` (the sequence puts the PLL in bypass while it changes, as EE-290 describes) | VERIFIED (bit name, `def21489.h`; the lock-wait reading follows the code) |
| bits 7:6 = `PLLD` | bit 6 is `PLLD4` (`PLLD2 = 0`, `PLLD4 = bit 6`, `PLLD8 = bit 7`, `PLLD16 = bits 7:6`); set while the PLL locks (writes 0 to 4) and cleared by the last write (`0x1C00C0` clears bits 7:6): **`PLLD = 2`** at the end. (An earlier reading called bit 6 the bypass bit: wrong, `PLLBP` is bit 15) | VERIFIED (`def21489.h`) |
| bits 20:18 = `SDCKR` | the last write sets bit 18 = `SDCKR2_5` (2.5:1 `CK` to `SDCLK`; `SDCKR2` 0, `SDCKR3` bit 19, `SDCKR3_5` bits 19:18, `SDCKR4` bit 20). At 400 MHz that is SDCLK 160 MHz, inside the 166 MHz limit of the datasheet | VERIFIED (`def21489.h`) |
| bit 9 = `DIVEN`, bit 8 = `INDIV` | `DIVEN` ("enable PLL divisor", `0x200`) is set in write 0, cleared in write 1 and set by the last write; `INDIV` ("input divider", `0x100`) is set in write 1 and cleared by write 3 (`0x13F` clears bits 5:0 and 8): **`INDIV = 0`** at the end, so `fINPUT = CLKIN` | VERIFIED (`def21489.h`) |

**What the data allow without the bit table.** The datasheet (Rev. B, Table 20, Figure 4) gives `fVCO = 2 * PLLM * fINPUT`, `fCCLK = fVCO / PLLD` with `PLLD` in 2, 4, 8, 16 (2 at reset), `fINPUT = CLKIN` or `CLKIN / 2` (`INDIV`), `fVCO` 200 to 800 MHz and `tCCLK >= 2.5 ns` for the 400 MHz grade (the ordering guide lists `ADSP-21489KSWZ-4B` at 400 MHz, 5 Mbit, 176 leads: the marking read on the Nord Piano 4 board, [hardware-architecture](hardware-architecture.md); the `-5B` 450 MHz grade allows `fVCO` up to 900 MHz, `fINPUT <= 25 MHz` for `PLLM = 18`; the grade of the Stage 4 chips is not read).

- `PLLM = 18` and `fVCO <= 800 MHz` give **`fINPUT <= 22.2222 MHz`**, whatever `CLKIN` and `INDIV` are (`pll2148x_max_finput_hz(18)`).
- With `PLLD = 2`: `fCCLK = 18 * fINPUT <= 400 MHz`. With `PLLD >= 4`: at most 200 MHz.
- The ARM's design master clock is 44.444 MHz. Straight into the PLL it would give `fVCO = 1,600 MHz`. With `INDIV = 0` (VERIFIED, section 3) the PLL input is `CLKIN` itself, so the oscillator on `CLKIN` is about 22.222 MHz, not 44.444 MHz divided by 2 (that alternative needs `INDIV = 1`, which the last write clears). `18 * 22.222 MHz = 399.996 MHz`, the 400 MHz grade, which is the natural reason for a multiplier of 18. `fINPUT` is within 10 ppm of the largest value `PLLM = 18` allows.

With the bit table read (`def21489.h`, 2026-11-29): **VERIFIED: `PLLD = 2`, `INDIV = 0`, `PLLM = 18`, `fCCLK = 18 * CLKIN`**. **ASSUMED: `CLKIN = fINPUT = 22.222 MHz`, so `fCCLK = 399.996 MHz = 9,216 F`** (the 400 MHz bound and the 10 ppm fit support it). A measurement of the CLKOUT/CCLK of a SY1SY2 or SMP chip would settle the oscillator.

## 4. ADSP-2157x chips (FX, PNO, ORG): CGU and SPORT

`sharc-sys --pno --census` and a scan of the six flat images (`audio_clock.py cgu`):

| Register (address) | Written value | Tag |
|---|---|---|
| `CGU0_CTL` (`0x3108D000`) | `0x1400` in FX, PNO and ORG, both cores (`BIT SET USTAT1 0x1400` right before the store): `MSEL = CTL[14:8] = 20`, `DF = 0` | VERIFIED value; field layout VERIFIED ([cces-block-header-check](cces-block-header-check.md): `BITP_CGU_CTL_MSEL 8`, mask `0x7F00`, `DF` bit 0) |
| `CGU0_DIV` (`0x3108D00C`) | read-modify-write, last write `0x4241`: `CSEL = 1` (`CCLK = VCO`), `SYSSEL = 2`, `S0SEL = 2` | EMPIRICAL (oracle reset value); field layout VERIFIED (`CSEL` [4:0], `S0SEL` [7:5], `SYSSEL` [12:8], `S1SEL` [15:13], `UPDT`/`ALGN` clear in `0x4241`); `S1SEL = 2` too; the divide semantics (`CCLK = VCO / CSEL`) stay ASSUMED |
| `SPORT0..3` control (`0x31002000`, `+0x80` for half B, `0x31002100`, `0x31002200`, `0x31002300`) | `0x020821F1` / `0x010821F1` / `0x000821F1` / `0x030821F1`, never a divider word (the `+0x04` register of each block is not in the census) | VERIFIED (census), no divider: clock and sync external |
| `SPORTx` `+0x08`, `+0x0C` | `0x1311`, `0x000FFFFF` in every block | VERIFIED value; reading ASSUMED: multichannel on, 20 enabled slots |
| SMP, SY1SY2 | `DM(0xC00) = 0x020C21F0`, `DM(0xC05) = 0xFFFFF` (`0x3829C4..0x3829DC`): same 20-slot mask, internal clock and sync bits clear | VERIFIED value, reading ASSUMED |

So no SPORT of any image divides a clock itself: the bit clock and frame sync come in on the SPORT pins. They are produced either by a board clock source or by the precision clock generators of the 2148x chips: SMP and SY1SY2 write the DAI/SRU/PCG registers (`DM(0x2430)`, `0x2450`, `0x2461`, `0x2478`, `0x2479`; SMP set-up routine `0x382844..0x382AF6`, SY1SY2 also `0x2460`, `0x2462`), which was **not decoded** at the time and is decoded in [sharc-sru-routes](sharc-sru-routes.md) (pin inputs, no PCG). A frame of 20 slots of 32 bits is 640 bit clocks, 27.8 MHz at `F`, above a 22.222 MHz input, so that clock is not a plain division of the oscillator either way. The only clock quantities the images fix are their own core clocks.

CCLK of an ADSP-2157x is `CLKIN * 20`. If those chips share the 22.222 MHz input, `CCLK = 444.44 MHz = 10,240 F`. **ASSUMED** (the chips' `CLKIN` is nowhere in the firmware).

**DMA descriptors of PNO core 1** (L2 `0x20004000..0x20004128`, read by hand from `core1_l2.bin`, field layout ASSUMED): five descriptor lists that move 40, 80, 20, 40 words and one 2D list of `XCNT 2 * YCNT 40 = 80` words per work unit; the pass ISR clears the status of the 2D one (`DM(0x31022330) = 1`, once per pass). With 20 slots per frame these are 2, 4, 1, 2, 4 frames per work unit, so the descriptors **do not by themselves decide** the frames per pass of a chip; the data path does (PNO core 1 fills six output sets of three four-word pairs per pass, two frames, [pno-full-pass](pno-full-pass.md) s1). A model that raises the pass interrupt from these descriptors would turn the 2 into a VERIFIED value for the other chips; it is not built.

## 5. The core timer in the images

`TPERIOD = 0xFFFFFFFF` once at boot (PNO core 1 `0x240782`) and `TCOUNT = 0x2400` inside the pass routine, followed by `BIT SET MODE2 0x20` (`TIMEN`) in PNO core 1 (`0x242240`); the same `TCOUNT` store is in PNO core 2 (`0x24BCC2`), ORG core 1 (`0x24BCEE`) and FX core 1 (`0x24261A`) (`sharc-disasm` of the flat images, code range `0x240000..0x2A0000`). No read of `TCOUNT` appears in PNO core 1. `0x2400` is **9,216, exactly the ADSP-2148x CCLK cycles of one frame** at 399.996 MHz, not the 10,240 of the 2157x at 444.44 MHz where the images run; the value looks inherited from code written for the 2148x chips. PNO core 1 needs 7,891 steps per pass and ORG Core2 6,377, so at one cycle per step (ASSUMED by `core/timer.rs`) neither pass reaches 9,216 cycles. The timer model of `nord-sharc` (`TPERIOD + 1` cycles between expiries) is unchanged and needs nothing from this note. Role of the timer: ASSUMED (an overrun guard).

## 6. ARM side

- **24 MHz** (`0x016E3600`) is the only clock integer in the ARM image: three pool words (v1.68 `0xC0050370`, `0xC00698F4`, `0xC029EE84`), the timer divisor of the 24 kHz tick ([arm-tick-timers](arm-tick-timers.md), D130). The board's 24 MHz input stays ASSUMED.
- The ARM image holds the AM1705 peripheral literals of its board support code (PLL0 `0x01C11000` at `0xC0067170` and `0xC006D20C`, PSC0, PSC1, SYSCFG0, SPI0, SPI1, I2C0, GPIO, UART1, UART2); `bank1` holds PLL0 and the 24 MHz constant too. A scan for McASP (`0x01D00000`) finds no base literal. SPI1 is the DSP link ([arm-dsp-protocol](arm-dsp-protocol.md)) and a channel scanner (section 11). The converter routes through the ARM's other buses and its own audio port are section 8. The converters' `MCLK / fs` ratio (the 512 above) stays ASSUMED.
- **The ARM does not hold `MASTER` as a number**: it holds `F` and `F / 2`, `2 F` only. `44.444 MHz` is the reading `F * 1024`.

## 7. Comparison and consumers

| Assumed before | Derived now | Where it lived | Change |
|---|---|---|---|
| `F = 43,402.34375` ASSUMED | same, VERIFIED as the firmware's rate, oscillator ASSUMED within 10 ppm | `runner/system.rs` `FRAME_RATE`, `nord-tools` bins, `leslie_probe::FS_DSP` | none (one definition, `audio_clock::FRAME_RATE_HZ`) |
| 2 frames per pass ASSUMED | VERIFIED for PNO core 1, ASSUMED elsewhere | `runner/system.rs` `FRAMES_PER_PASS` | none |
| 46.08 us | 46.0805 us exact, 46.08 us the rounded quote | `pass_period_s` users, `lle_sharc_bench` budget (`{:.2}` prints 46.08) | none at printed precision |
| 207,360 host cycles (4.5 GHz ASSUMED) | same, from `PASS_PERIOD_NOMINAL_S` | `uop_report::model::BUDGET_CYCLES` | none (the exact period would add 2 cycles) |
| 128 frames = 2.667 ms (48 kHz) | 2.949 ms at `F` | `core/jit_diff.rs` `RT_BUDGET_MS`, two `#[ignore]` benchmarks | **printed "x RT" of those two benchmarks rises by 10.6 %** (budget grew); no assertion involved |
| passes per ARM tick `1,388,875 / 1,536,000` | the same ratio; new test ties it to the module | `nord-lle/src/clock.rs` | none |

Not changed, listed so nobody reads them as derived: `--rate` defaults of 48,000 for the WAV header in `sharc-sys`, `sharc-org`, `sharc-pass` and `sharc-ref` (the header rate only; the samples are at `F`, so such a file plays 10.6 % fast), the `nord-core` constants (`FIRMWARE_FRAME_RATE_HZ`, `farfisa_wheels::DSP_FRAME_RATE = 43,402.6`, which is 6 ppm above `F`, `fx_live_native::FRAME_RATE`, `fx_cases::FS`), and `hardware-architecture.md` s3.3 (24.576 MHz, already corrected there).

## 8. ARM audio port and converter set-up (2026-12-26, OQ45 b)

Method: boot OS v1.66 and v1.68 in `nord-arm` with a store census on SPI0 and McASP1 (`cargo test --release -p nord-arm --lib converter_census` with `NS4_ARM_CODE_168` / `NS4_ARM_SRAM_168` or the `_166` pair), and read the I2C transaction log. Both versions give the same result.

| Route | What the boot does | Tag |
|---|---|---|
| I2C0 | addresses only slaves `0x50` and `0x51` (the EEPROMs). No converter is set up over I2C | VERIFIED (boot) |
| SPI0 | writes its set-up registers; the data bits written to `SPIDAT0` / `SPIDAT1` are zero. No converter word is sent | VERIFIED (boot), outside the stubbed SPI transfer routines |
| McASP1 (`0x01D04000`) | `AFSRCTL = AFSXCTL = 0xA00` (20 slots, external frame sync), `RFMT` / `XFMT` with 32 bit slots, `ACLKRCTL`, `AHCLKRCTL`, `ACLKXCTL`, `AHCLKXCTL` all 0 (external clocks), `PDIR = 0x820`: `AXR5` and `AXR11` transmit, `AXR10` receives | values VERIFIED (boot); the register and field names are the TI McASP layout, ASSUMED (not re-read from the TRM) |

- The ARM is a clock slave on a TDM bus of **20 slots of 32 bits, 640 bit clocks per frame**, the same frame as the DSP SPORT masks of section 4. At `F` that is a 27.778 MHz bit clock, which comes from outside the ARM.
- So the ARM does not set the frame rate, and it configures no converter in the boot. A converter is pin strapped, runs on its reset values, or is set up by a DSP. Which of these is not known.
- Limits: the SPI transfer and DSP download routines are stubbed in this harness (without them the boot does not finish), so traffic inside them is not seen; they are the DSP link. Only the boot was watched.
- Open: what the ARM sends on `AXR5` and `AXR11` and reads on `AXR10`.

## 9. The board's audio rate from a hardware recording (2026-12-26)

Under MST CLK the arpeggiator follows the Master Clock word, which **PNO core 1** advances by `tempo word >> 8` per pass ([pump-clock-writer](pump-clock-writer.md) s1). The step of a recorded arpeggio therefore measures the DSP pass rate. It does not measure the ARM timer, so the audit's plan to read the ARM tick from this video does not work.

```bash
python tools/arp_clock.py docs/research/data/arp-video-onsets.json --tempo 100
```

| Quantity | Value |
|---|---|
| Step at `F`, tempo 100, 1/16 | 150.0004 ms |
| Step in the recording (A:16, four windows, longest lag of each) | 149.9700 ms |
| Board audio clock against `F` | **+202 ppm**, half spread of the windows 200 ppm |

- EMPIRICAL: the board's audio clock is `F` within 500 ppm (0.9 cent). It assumes that the recording's own clock is much better than that (ASSUMED) and that the program ran at its stored tempo (the 150 ms matches).
- It excludes a 48 kHz (106,000 ppm) or 44.1 kHz (16,000 ppm) frame rate, and it agrees with 2 frames per PNO pass (1 frame would halve the step).
- It cannot tell 44.444 MHz from 400 / 9 MHz (10 ppm).
- The ARM crystal against wall time needs a recording of an arpeggio with MST CLK off. None is in the repository.

## 10. The pitch of held chords in official demos (2026-12-26)

Sources: the demo WAVs `74 FloresCanto` and `70 DoctorZ` and the program bundle of the EP Classics page ([ep-classics-demos](ep-classics-demos.md), download approved by the repository owner), kept outside the repository. Each of four held chords (1.2 to 3.7, 7.0 to 8.7, 9.2 to 11.0 and 11.9 to 15.0 s; the notes read from the spectrum) is rendered from the same program with `ns4 render-patch --notes`, so the tuning of the samples cancels.

```bash
ns4 render-patch "Program/Bank G/74 FloresCanto.ns4p" --backup <bundle> --notes 43,50,57,58,60,65 \
    --velocity 60 --hold 190000 --frames 200000 --wav w1.wav   # 44,54,57,60,65; 37,49,53,56,57,60; 36,51,58,60
python tools/demo_pitch.py 74.wav --pair w1.wav=1.2:3.7 --pair w2.wav=7:8.7 --pair w3.wav=9.2:11 --pair w4.wav=11.9:15
```

| Demo | Render velocity | Partials | Recording minus render, median | Quartiles |
|---|---:|---:|---:|---|
| 74 | 60 | 27 | -0.51 cent | -0.85 to -0.34 |
| 70 | 60 | 26 | -0.43 cent | -1.02 to -0.17 |
| 74 | 94 | 29 | -1.17 cent | -2.47 to -0.46 |
| 70 | 94 | 29 | -1.12 cent | -2.76 to -0.33 |

- **EMPIRICAL: the recordings are within 2 cent (1,200 ppm) of our render at `F`,** and probably 0.4 to 1.2 cent under it.
- What is inside that number, not separable: the board's audio clock against `F`, the recorder's clock (ASSUMED within 0.2 cent), the instrument's master tune (ASSUMED 0; it is a system setting, not stored in the program), the velocity layer played (the demos do not give the velocity; the two renders differ by 0.7 cent) and the error of our piano pitch law. The two demos share one performance, so they are not independent.
- It confirms that the frame rate is not 48 kHz or 44.1 kHz. It does not improve on the arpeggiator bound of section 9 (500 ppm), agrees with it within its own error, and says nothing about `CLKIN` or the 10 ppm between 44.444 MHz and 400 / 9 MHz. A dry tone from a synth oscillator on a known program would be needed for 0.1 cent.
- A separate check of other recordings, made the same day, agrees within about 1 cent ([more-recordings](more-recordings.md)). The same note reads the ARM crystal as `24.00x` MHz from board photos (EMPIRICAL, low confidence); the audio crystal stays unread.

## 11. The SPI1 users and the converter set-up (2026-12-27, OQ45 b)

```bash
python tools/arm_spi_users.py target/fw_unpacked/bank0_CODE.bin      # and target/fw_unpacked168
python tools/audio_clock.py bus FX/core1_sram.bin FX/core2_sram.bin PNO/core1_sram.bin PNO/core2_sram.bin ORG/core1_sram.bin ORG/core2_sram.bin
uv run pytest tools/tests/test_audio_clock_firmware.py
```

**ARM (`bank0`, v1.66 and v1.68).** One function, the port constructor (v1.66 `0xC00655D4`), is the only code that loads the SPI1 base. Four classes call it:

| User (v1.66) | What it is | Data format set-up |
|---|---|---|
| `0xC0067950` | SY and SMP objects (path 1 of [arm-dsp-wire](arm-dsp-wire.md)) | `0xC00114E0` (`SPIFMT0`) |
| `0xC0067D40` | FX, PNO and ORG objects (path 2); reads go through `0xC00117E8`, `0xC00119A4`, `0xC0011B60` | `0xC0011660` |
| `0xC0068138` | DSP boot download (`0xC0064E7C`) | both of the above |
| `0xC00686F8` | **channel scanner**, not a DSP | `0xC0011660`, or inline `SPIFMT1` |

The scanner (VERIFIED, disassembly):

- It sends 16-bit words. Each word is the port's format and chip-select word OR `(index & 0x1F) << 11`, and it reads `SPIBUF` back (methods `0xC005B320` and `0xC00639C0` for its two variants).
- It asks for 970,000 Hz (`0xECD10`) in one variant and writes prescale 235 (966 kHz from 228 MHz) in the other. 228 MHz is ASSUMED for the board (OQ47).
- Board init builds it only when two board option flags are set. The harness leaves them zero, so no boot census sees it.
- **ASSUMED:** it reads the analog controls through an ADC. It walks an index and reads a reply each time, and nothing in the words writes a register value. A board photo, the service manual or a logic analyzer would confirm it. It may also be the analogue path that [firmware-gesture-timings](firmware-gesture-timings.md) did not find in the panel matrix.

The reads at `0xC00119A4` that [sample-voice-gate](sample-voice-gate.md) takes for a panel or pedal chip are the DSP read routine of path 2 (the harness layout calls it `spi_read4`).

**ADSP-2157x (FX, PNO, ORG).** The only SPI or TWI block any of the six core images addresses is SPI2 (`0x31044000`), the ARM link, set up as a slave ([periph-header-check](periph-header-check.md): `CTL.MSTR = 0`). No image addresses SPI0, SPI1 or TWI0..2 (VERIFIED for immediates and aligned data words; a computed address would be missed; the TWI base addresses are ASSUMED from the public SC5xx map).

**ADSP-2148x (SY1SY2, SMP).** The start-up routes connect only `SPI_MISO` of the SPI, as a slave output, and no TWI signal ([sharc-sru-routes](sharc-sru-routes.md) s3.3). VERIFIED for the start-up path.

**Result.** No converter is set up over I2C, SPI or the ARM's audio port by any processor in the paths read. So the converters run on pin straps or reset values, or are driven by GPIO bit-banging, which is not excluded (ARM GPIO and DSP port writes are not decoded signal by signal). **No firmware byte states a converter `MCLK / fs`, so `MASTER_HALF_HZ` and `CLKIN = 22.222 MHz` stay ASSUMED** ([D1888](../decisions/D1888-clkin-and-the-half-master-stay-assumed.md)).

**What the hardware data can and cannot test.** The arpeggiator step (s9, rerun 2026-12-27: +202 ppm, window half spread 200 ppm) and the demo chords (s10, within 2 cent; not rerun, the recordings are not in the repository) both measure the audio frame rate. The frame rate comes from the SPORT clock pins, not from the core PLL, so neither says anything about `CLKIN`. The 512 in `MASTER_HALF_HZ` also has less support than it looks: a 20 slot, 32 bit frame needs a 640 F bit clock (27.778 MHz), which neither 512 F nor 1,024 F divides into.

**Not read.** `bank1` (the second ARM program in the update) has its own port constructor with two callers; it was not traced. Calls through vtables are not followed by the tool.

## Implications

- The real-time numbers of [org-system-run](org-system-run.md), [sharc-lle-realtime](sharc-lle-realtime.md) and the LLE epic keep their values: `F`, 2 frames per pass and 46.08 us are now VERIFIED against the firmware (PNO core 1) or bounded to 10 ppm, not ASSUMED. The hardware cycles per pass are new: **18,432 on the 2148x chips, 20,480 on the 2157x chips** if they share the input. ORG Core2 (6,377 steps) and PNO core 1 (7,891) are 2157x chips and use 31 % and 39 % of 20,480 cycles at one cycle per step (35 % and 43 % of 18,432). That ratio is a plausibility check on the cycle model, not a measurement.
- The oscillator and the converters' ratio are the only inputs of the chain that no firmware byte fixes. Everything built on `F` (pitch, delay words, SY fade knee) is already tied to the ARM's value, which is what the board runs at to the extent the ARM and DSP designs agree.
- `docs/research/hardware-architecture.md` s3.3 (24.576 MHz, 48 kHz) stays wrong; `sharc-lle-realtime.md` was titled "at 48 kHz" while its numbers use 46.08 us.

## Follow-ups

1. Read the `PMCTL` bit table (`PLLD`, `INDIV`, `SDCKR`, `DIVEN` positions) from `def21489.h`; then `PLLD` and `INDIV` move from ASSUMED to VERIFIED, and `CCLK_2148X_HZ` follows.
2. Done (s8 and [sharc-sru-routes](sharc-sru-routes.md)). Trace the DAI/SRU setup of SMP (`0x382844..0x382AF6`) to see which pin supplies the SPORT clock and frame sync, and whether a converter is configured by software.
3. Read the board: crystal markings (service manual `MainBoard B vers 1.41`, photos) for the oscillator and the converter ratio; or a held tone in a hardware clip for `F` to 0.1 cent (audit row A05, bean `ns4-lla5`).
4. A SPORT/DMA model for the pass interrupt (descriptor `XCNT * YCNT` against the slot count) to turn "2 frames per pass" into a VERIFIED value for ORG Core2, SY and SMP.
5. Retire the stale 48 kHz WAV-header defaults of the `sharc-*` tools (they change output files, so they need their own decision).

## Boot kernel origin (2026-11-29)

The SY1SY2 and SMP boot kernel is the ADI `489_spi` loader kernel shipped in CCES 2.12.1 (`SHARC/ldr`), assembled and compared word by word: 153 of 204 words identical. Differences: four jump targets (word indexes 0x1c, 0x1e, 0x28, 0x2a, retargeted to the firmware's boot-info reader), the `PMCTL` block (the scratch register `USTAT1` becomes `USTAT3`, and one `PMCTL` constant `0x8010` becomes `0x8012`), and the user init tail (words 0xB2..0xCB replaced). Only counts and indexes are recorded here, no vendor words (D20, D128). The same 153 words match the `469_spi` and `479_spi` kernels too (they tie), so "ADI SPI loader kernel" is the exact claim ([cces-startup-boot-check](cces-startup-boot-check.md)). So the PLL sequence is ADI's stock one with the `PLLM`/`SDCKR` values changed by the vendor.
