# Which ring half a DSP pass uses: hop latency, pass phase and what `default_routes` gets wrong

- **Checked:** 2026-12-27, OS v1.66 (container fnv1a64 `5fd75f195e3671be`), bean `ns4-lla4` (audit rows A04, A09).
- **Sources (local, never committed):** the FX, PNO and ORG images of the OS update (`tools/ns4_dsp_images.py`, `tools/ns4_dsp_ldr.py --sram`), listings from `sharc-disasm` and `crates/nord-lle/tests/pass_phase_checks.rs`. Earlier notes: [dsp-port-topology](dsp-port-topology.md), [lle-fx-routing](lle-fx-routing.md), [sharc-sequencer](sharc-sequencer.md), [audio-clock](audio-clock.md).
- **Question:** every SPORT ring has two halves. Which half does a pass read and write, and so what latency does a chip to chip hop cost and how do the pass starts sit against each other?

Tags: **VERIFIED** = reproduced by a test or command on the images, **EMPIRICAL** = read from a listing or measured once, **ASSUMED** = chosen.

## 1. The firmware samples the DMA position and uses it one pass later

| Core | Selector word | Sampled register (`ADDRSTART`) | Ring | Compare value (first buffer) |
|---|---|---|---|---|
| FX core 1 | `DM(0xC0450)` | `DM(0x31022204)`, SPORT2A | receive | `0x28300830` |
| FX core 2 | `DM(0xC03D3)` | `DM(0x31022204)`, SPORT2A | receive | `0x28300830` |
| PNO core 1 | `DM(0xB0158)` | `DM(0x31022084)`, SPORT0B | receive | `0x28AC01E0` |
| PNO core 2 | `DM(0xB2EF3)` | `DM(0x31022084)`, SPORT0B | receive | `0x28AC01E0` |
| ORG core 1 | `DM(0xB2EF3)` | `DM(0x31022104)`, SPORT1A | receive | `0x282C01E0` |
| ORG core 2 | `DM(0xB2EF3)` | `DM(0x31022104)`, SPORT1A | receive | `0x282C01E0` |

| Fact | Tag |
|---|---|
| Each core has one store to its selector, a service routine copying that register | VERIFIED (`every_strip_core_reads_the_selector_before_it_arms_the_sampling_timer`) |
| The pass routine loads the selector once, compares it with the first buffer, and arms the core timer (`TCOUNT = 0x2400`) a few instructions later | VERIFIED (same test) |
| The compare value is the first buffer of a two half receive ring of 80 word units | VERIFIED (`every_compare_value_is_the_first_buffer_of_a_receive_ring`) |
| The service routine is the one the timer interrupt reaches (vector 11 stops the timer and jumps to it) | EMPIRICAL ([sharc-sequencer](sharc-sequencer.md) s2) |
| So the value a pass compares was sampled 9,216 core cycles after the start of the pass before (about 21 us of a 46 us period at 444 MHz) | EMPIRICAL; the core clock is ASSUMED ([audio-clock](audio-clock.md)) |
| Equal to the first buffer, the pass takes the first half of its rings (receive and transmit); else the second | EMPIRICAL: forced values on the booted FX core 1, PNO core 2 and ORG cores read and wrote the matching halves (throwaway probe, not committed) |

Call the half the DMA moves in period `n` `h(n) = n mod 2`. The pass of period `n` compares the sample of period `n - 1` and so uses `h(n - 1) = h(n + 1)`: the receive half that was filled in the period before, and the transmit half that the DMA will send in the period after. Sampling mid period keeps the value away from the descriptor switch.

## 2. Latency and pass phase

One **period** is one ring half: one tone pass, one FX pass ([fx-unit-rates](fx-unit-rates.md)).

| Step | Period | Tag |
|---|---|---|
| Tone pass runs and writes transmit half `h(n + 1)` | `n` | follows from s1 |
| The DMA sends that half; the receive ring of the FX chip fills the same half | `n + 1` | ASSUMED: the rings of both chips switch halves together |
| The FX pass reads it and writes the DAC half it will send next | `n + 2` | follows from s1 |
| The DAC gets it | `n + 3` | ASSUMED as above (the DAC ring belongs to the FX chip) |

| Result | Value | Tag |
|---|---|---|
| Tone chip to FX chip hop | 2 periods from the start of the producing pass to the start of the consuming pass (4 frames at 43,402 Hz, 92 us) | derived, on the ring alignment ASSUMED |
| Tone pass start to DAC | 3 periods (6 frames, 138 us) | the same |
| Phase of FX against tone passes | each chip's pass starts when a half of its own transmit ring ends (SEC source 94 or 90, [dsp-port-topology](dsp-port-topology.md)); the DAI decode (s6.1 there) confirms FX core 1's `PCG0_B` drives one 20-slot TDM clock/FS and every TDM port on FX, PNO and ORG takes a single clock/FS pin pair. The PCB net connecting FX `PB01`/`PB02` to FX `PB16`/`PB15`, PNO `PB01`/`PB02` and ORG `PB01`/`PB02` is still inferred (OQ105) | EMPIRICAL per-chip routing; PCB net ASSUMED |
| `AudioBus` and the firmware routing | one tick per hop: the FX pass reads the newest transmit half, about one period early. A constant delay, not a change of the signal | stays ASSUMED as a simplification |

FX core 1's `SPORT3A`, the ring whose interrupt starts its pass, carries the PRU0 delay lines out ([lle-pru-delay](lle-pru-delay.md) s1): two 20-word slots per 40-word half, one slot per DSP frame of a 2-frame tone pass, on the same `PCG0_B` TDM clock as the strips.

## 3. Gains

No DMA descriptor has a scale field ([dsp-port-topology](dsp-port-topology.md) s2). The strip `SPCTL` words (`0x...21F1`) select 32 bit words with data type 0, no companding (EMPIRICAL field reading, the 2157x layout is not checked against its reference). So a chip to chip hop carries words unchanged and every gain is in DSP code, which the LLE executes. The gains of `default_routes` (1.0) are right for the wrong words.

## 4. `default_routes` against the firmware

`load::default_routes` is kept as the library default because tests pin its digests. It differs from the images in every strip:

| `default_routes` | Images |
|---|---|
| All tone chips add into one FX core 1 input block, stereo frames | Three transmitters fill three separate 80 word blocks, split word by word between FX core 1 and 2 ([lle-fx-routing](lle-fx-routing.md) s1) |
| `fx1 -> fx2` | No such ring: FX core 1's rings write core 2's memory directly, and `DM(0xC0180)` of core 2 is one of its transmit buffers |
| `fx2 -> host` | The DAC ring is FX core 1's |
| SY and SMP as frames | SY goes to the three synth cores, SMP to both FX cores (s5, s6 there) |
| One tick per hop | 2 periods (s2) |

The bus carries stereo frames, so it cannot express the strips; `fw_route` does, and `lle_engine_run` uses it by default (D1751).

## 5. The pass-input words `0xB0078` and `0xB00C8`

`runner/system.rs` re-stores them in the standalone harness. In the LLE engine the firmware routing writes the SY frame into `0xB0078`. `0xB00C8` is filled by the `SPORT3B` ring of ORG core 1, which is fed by **`PNO SPORT1A`** (core 2 `DM(0xB00C8)` x 2, written by `PNO core 1` via `DM(0xB0159)`/`DM(0xB015A)` = `0x0A2B00C8` / `+0x12`), **not** by `FX SPORT2B` (`EMPIRICAL`, board net `ASSUMED`, [dsp-port-topology](dsp-port-topology.md) s3, s4). To Rotary plays no part: the missing feed affects any program with active `ORG` synth voices. Opt-in `NS4_LLE_PNO_TO_ORG=1` forwards `PNO2 DM(0xB00C8)` / `0xC00C8` into `ORG1`/`ORG2`; on `12dB Sweep` (36-note chord, `--fx-reverb off`, no To Rotary) it moves `host` RMS by -0.45 dB (`0.060208` -> `0.057136`, `dsp-port-topology.md` s4).

## 6. The rings over the SPORT DMA model (`ns4-sp0r`)

`NS4_LLE_SPORT_WIRE=1` with the firmware routing at the firmware FX pass rate (`nord_lle::fw_route::wire`, default off) replaces the strip pass copy.

| Step per tick | Source | Tag |
|---|---|---|
| Each of FX, PNO and ORG gets one `Sc57x`, programmed with the `DSCPTR_NXT` / `CFG` values its booted core 1 wrote, over its L2 descriptors | registers and images | VERIFIED (`the_wire_is_found_in_the_registers_of_the_booted_chips`) |
| The six selector words of s1 get the first buffer of the half the DMA moved in the period before | s1 | VERIFIED order, EMPIRICAL mid period sample |
| Each strip transmit channel moves one half, its words go into the FX receive channel of the same block | D364 model | ASSUMED block pairing, ASSUMED common phase |
| The FX cores no longer get the fixed ping value, PNO core 1 no longer the pass count toggle | | |
| FX core 2's output is stored at the address it points to | the pointer follows its own selector | ASSUMED one tick |
| SY frame, SMP units, PNO core 1 window writes | unchanged from D482 | |

Result on v1.66, note 60 velocity 100 at tick 2,000, off at 5,000, 14,000 ticks, `--keep-boot-ports --volume 127 --fx-reverb off --fx-routing firmware`, factory programs, host at 43,402 Hz. The wire render against the pass copy render, best integer lag and the residual energy at it relative to the signal, frames 3,000 to 18,000, left and right (EMPIRICAL, `--wav`, compared with an uncommitted script):

| Program | Lag (frames) | Residual |
|---|---:|---:|
| B3 Old Forest | 4 | -140 / -142 dB |
| Farfisa II | 4 | -134 / -134 dB |
| Smooth Lead | 4 | -78 / -78 dB |
| Oo Pad Whl | 4 | -82 / -86 dB |
| Smooth Lead, program change at 6,000 and a note at 16,000 (FX core 2 in use; frames 28,000 to 46,000) | 4 | -86 / -84 dB |

So the rings carry the same words as the copy, **2 periods (4 frames) later**, which is one chip hop minus the copy's own delay as derived in s2: the DAC ring is not modelled, so the third period does not show. Two runs gave the same digest.

Controls on B3 Old Forest, one temporary edit each: flipping the sampled half for the FX cores only gives a lag of 2 frames, for the tone cores only 6. Flipping both leaves 4, because this model moves a half at once at the start of a tick, so the two errors cancel: the lag does not test the absolute phase, which rests on s1.

```bash
NS4_LLE_SPORT_WIRE=1 cargo run --release -p nord-tools --bin lle_engine_run -- --dir DIR --ticks 14000 --runs 1 --note-on 2000:60:100 --note-off 5000:60 --keep-boot-ports --volume 127 --fx-reverb off --fx-routing firmware --wav OUT.wav
```

Not covered: the FX to tone rings (To Rotary bus, `rotary_loop` is refused next to the firmware routing), the DAC ring, SY and SMP ports (ADSP-21489, no model).

## Reproduce

```bash
NS4_LLE_DIR=DIR cargo test -p nord-lle --test pass_phase_checks
```

## Implications

- Hop latency and pass phase follow from the listings and the ring depth, up to one assumption: all chips' rings switch halves together.
- The harness's fixed ping value for FX and the pass count toggle of PNO core 1 are stand-ins for the sampled word. A wire model that moves the rings has to drive all six selectors.
- `default_routes` stays; the difference is in s4.

## Follow-ups

- Confirm the common frame clock from the DAI routing (ADSP-SC57x/2157x Hardware Reference) or a probe on a unit (OQ105).
- Carry the FX to tone rings (To Rotary) over the wire.
