# The piano and synth delay time is run by PRU0

- **Checked:** 2026-12-23
- **Sources (local, never committed):** OS v1.66 (`bank0_CODE.bin`, `bank0_SRAM.bin`), the PRU0 program the boot loads (`tools/pru_delay.py extract`, 1228 bytes, kept under `target/`), the `unicorn` harness with the stage install rig (`tools/fx_enable.py`), the interpreter `tools/pru_emu.py`. Numbers only. Follows [fx-delay-fade](fx-delay-fade.md) s2.
- **Question:** where does the ARM delay time method `0xC01FF70C` send the time of the piano and synth units, and what happens on a change?

## 1. Path

The AM1808 PRU0 (data RAM `0x01C30000`, instruction RAM `0x01C38000`) moves the delay memory of the piano and synth units. The ARM writes a 12 byte record per unit:

| Offset | Field | Meaning |
|---|---|---|
| `8 + 12 u` | `lenA` (u32) | delay in samples of the unit (synth `2F`, piano `F`) |
| `+4` | `lenB` (u32) | the previous delay |
| `+8` | `step` (u16) | weight step (Digital) or pole numerator (Analog) |
| `+10` | `flags` (u8) | bit 7: two samples a frame (synth); bit 6: glide |

Edit unit 0 (synth) writes record 0 and unit 4 (piano) record 3, no other record. VERIFIED (`tools/pru_delay.py record`). Records 1, 2 and 4 are read as the other synth and piano units (EMPIRICAL: their initial flags in the program).

Once a DSP frame the program reads the two taps from SDRAM, updates the weight and hands taps and weight to the DSP, whose routine computes `w A + (1 - w) B` (`fx/fw_delay.rs`, `tap`).

## 2. What the ARM writes

`python tools/pru_delay.py record bank0_CODE.bin bank0_SRAM.bin` calls `0xC01FF70C` on the delay object with three successive times and checks the writes:

| Mode (`object +0x78`) | Writes per change |
|---|---|
| Digital (0) | `lenB = old`, `step = 0` (weight to 0), `lenA = new`, `step = 15` |
| Analog (1) | flags bit 6 and `step = 8190` already set; each change writes only `lenA = new` |

VERIFIED (`record`: units 0 and 4, both modes, three changes each). Read from the listing, not checked by `record`: the setter `0xC020564C` sets the glide bit and `step` when the mode takes effect. The organ unit gets DSP words instead ([fx-delay-fade](fx-delay-fade.md)).

## 3. The program, executed

`python tools/pru_delay.py check target/pru0.bin`, synth and piano records:

| Item | Result | Tag |
|---|---|---|
| Fade weight stored to the DSP after `n` frames | `min(15 n, 32768)` at `n` = 1, 10, 1000, 2184, 2185, 3000; full on frame 2185 = 50.3 ms | VERIFIED |
| Glide, position error after 4096 frames | 0.36766 of the start (pole `8190/8192`: 0.36783); time constant **94.3 ms** | VERIFIED |
| Taps | `lenA` and `lenB` behind the write position: 64 bytes a slot, one sample a slot on piano, two on synth | VERIFIED |

So all three delay units cross-fade for 50 ms in Digital mode. In Analog mode piano and synth glide with 94 ms, not the organ's 75 ms that the port had `ASSUMED` for them.

## 4. Port

- `FirmwareFx::delay_time_fade` now runs on every unit.
- `FirmwareFx::delay_analog_fw` uses the 8190/8192 pole on piano and synth.
- Both stay off by default. The default render is unchanged.
- A Master Clock tap is a live change: it no longer drops the fade or snaps the Analog glide (`retune_delay_time`; only a program load snaps).

## 5. Limits

- **The ARM writes a new time at most every 250 ms in Digital mode, and an early change waits 250 ms from itself** (2026-12-24, corrects the earlier readings: "waits for the fade", "restarts the fade", "lands 250 ms after the last write"). The caller of `0xC01FF70C` (`0xC0024D80`) subtracts the last write time from the 24 kHz tick `0x80001DC0`. At 5,999 ticks or less it arms a timer of 250 ms **at that moment** (`0xC0024E9C`, `0xC009CFF8`), writes nothing, and looks at no further change while the timer is pending (`0xC0024D74`); when it expires it writes the time of then. `pru_delay.py record`, on the organ, synth and piano units, with the tick held at the comparison: a new edit 0 or 5,999 ticks after the last write makes no call, 6,000 ticks after it one call, and a change 4,800 ticks (200 ms) after a write is written 10,820 ticks (451 ms) after that write. The fade lasts 50 ms, so no change reaches a fade in flight. VERIFIED; ASSUMED that a Master Clock tap is limited the same way. In Analog mode the last write time is not always stored; the port applies no limit there.
- The program itself would restart a fade mid-flight: the ARM runs **30,646 instructions** between `step = 0` and `step = 15` (`record` asserts more than one PRU frame), so the zero is read (`check`: weight 15 one frame after a second change); with the zero unread the fade just continues (`check`). The ARM never gets there.
- The interpreter covers only the instructions this program uses; no second PRU reference checks it. The measured weight and pole agree with the words the ARM writes.
- No hardware recording.

## 6. Factory programs

`python tools/fx_delay_census.py "<backup>.ns4b"`: 148 of 384 programs have a delay on in a piano or synth layer that sounds in Scene I (section and layer on; an enabled section with an empty layer mask counts layer A, as the firmware's view refresh does. Without that fallback the counts are 144 here and 1 for the organ), 45 of them one in Analog mode, 107 one in Digital; none morphs the time of a Digital one. No static render changes: a program load snaps the delay time (`snap_delay_time`), so neither the fade nor the glide runs until the time or tempo changes while playing.

## Implications

- The roadmap item "delay time change on the piano and synth units" is closed.

## Follow-ups

1. Done (s5): 250 ms, retry from the refused change. Left: the path a Master Clock tap takes.
