# The keybed is scanned by PRU1 (audit row A02, bean `ns4-lla2`)

- **Checked:** 2026-12-27
- **Sources (local, never committed):** OS v1.66 and v1.68 (`target/fw_unpacked/`), factory bank v1.66, TI SPRUH94D and SPRS657F (public). Code: `crates/nord-arm/src/machine/keybed.rs`, `crates/nord-arm/src/pru.rs`. No firmware byte, table or listing is committed (D20, D128).
- **Question:** which peripheral reads the keybed, what does it hand to the ARM, and can the harness feed key events through that path?

Tags follow `.agents/rules/provenance-in-code.md`. Checks named `keybed` run with `NS4_ARM_CODE_166` / `_168` and `NS4_ARM_SRAM_166` / `_168` set: `cargo test --release -p nord-arm --lib keybed`.

## 1. Result

| Item | Finding | Tag |
|---|---|---|
| Reader | **PRU1**, one of the two PRUSS cores, running a program the ARM loads from its image (`0xC0283ED4`, started by the loader at `0xC00410C0`). The same program scans the panel's analog controls through an SPI ADC on another event | VERIFIED (load: `the_firmware_starts_pru1_as_the_model_reads_it`; the ADC part is read from the program, not run) |
| Lines | 8 one-hot select lines written to EMIFA CS3 `0x62004000`, 5 row bytes read from `0x62004000..0x62004004` | VERIFIED (port writes and reads of the running program) |
| Mask | On start the program copies 44 bytes from ARM RAM to its data RAM `+0x40` and masks every row with them. For this board they hold 3 bits for each of 73 keys | VERIFIED (`the_firmware_starts_pru1_as_the_model_reads_it`) |
| Hand-over | After each full scan the program copies the 44 bytes to ARM SRAM `0x8000F840` (the address is one of its parameters) | VERIFIED (`a_key_reaches_the_arm_buffer_at_its_word_and_group`) |
| Consumer | A tick wheel slot of the 24 kHz timer (every other tick, 12 kHz) compares the matrix with its last copy and calls `0xC0093C00` per changed word, which calls one key object per 3-bit group (`0xC008F4A8`) with the 64 bit tick | EMPIRICAL (disassembly, and the event records of runs) |
| Contacts | 3 per key, closing in the order bit 0, bit 1, bit 2. Note-on is sent when the third closes | EMPIRICAL (runs: the first two alone send no note) |
| Velocity | **Computed by the ARM** from the tick times of the contacts; the PRU sends states only | VERIFIED (`a_faster_press_sends_a_higher_velocity`) |
| Start wait | The boot's wait on PRU1 data RAM `+0x10` (poll breaker, D270) is this program's countdown of 4 full scans | VERIFIED (`attach_keybed` drops the breaker entry and the boot reaches the main loop) |

This replaces the open item of [keybed-link](keybed-link.md) F7 to F9 and A3: there is no keybed MCU and no serial link. UART2 stays the MIDI input.

## 2. Matrix layout

A key is matrix position `8 * group + line`, `line` the select bit, `group` 0 to 10. Each group is 3 bits of the line's 40 row bits:

| Group | Row bits |
|---|---|
| 0 to 4 | `3g .. 3g+2` |
| 5 to 9 | `16 + 3(g-5)` onwards |
| 10 | 32 to 34 (the fifth byte; unused on 73 keys) |

The ARM buffer holds one 32 bit word per line (word `w` = line `7 - w`) for bytes 0 to 3, then the eight fifth bytes, then 4 bytes not decoded.

**73 key board (the harness strap):** note `n` is position `n - 21`, notes 28 to 100 (`a_pressed_key_is_sent_as_its_note_and_released` checks 28, 61, 100). Other boards were not run (ASSUMED: the strap byte selects them).

## 3. The model

`Machine::attach_keybed` (opt-in) runs the firmware's PRU1 program in `nord_arm::pru`, read from instruction RAM once the ARM has enabled PRU1 and written the countdown. Modelled outside the SoC:

| Part | Model | Tag |
|---|---|---|
| Contacts | The row bytes of the selected line on the port | VERIFIED as above |
| Scan pacing | System event 3, four times per 24 kHz tick (96 kHz), so 8 lines give 12 kHz full scans | ASSUMED: the firmware sets Timer0 to 96 kHz with no ARM interrupt ([arm-tick-timers](arm-tick-timers.md)) and compares at 12 kHz; TI's public documents hold no PRUSS event table |
| Boot | The boot driver also serves 96 events per 1 ms chunk | ASSUMED (the start wait needs about 32) |
| Analog event 11 and its SPI ADC | Not raised | The ADC wait (`+0xA8`) stays with the poll breaker |

## 4. Velocity of the firmware

MIDI out velocity against the ticks between contacts (both transits equal, erased program memory, v1.66):

| Ticks | ≤24 | 48 | 96 | 192 | 384 | 640 |
|---|---:|---:|---:|---:|---:|---:|
| Velocity | 127 | 97 | 69 | 42 | 18 | 1 |

`keybed::VELOCITY_POINTS` holds 33 such pairs (EMPIRICAL) and `transit_for_velocity` inverts them; `the_strike_of_a_velocity_is_sent_as_that_velocity` gets 20, 50, 80, 100 and 127 back within 2 on v1.66 and v1.68. The two transits do not weigh equally (48 then 768 ticks gives 1, 768 then 48 gives 71); the law was not decoded. The release transit of a stroke is fixed at 96 ticks (ASSUMED).

## 5. Through `Arm0` against the captures

`Arm0` sends channel 1 notes to an attached keybed and everything else to the MIDI input. The method is that of [lla2-note-words](lla2-note-words.md) (program `B3 Chords n Solo`), with the key held 200 ticks in a 12,400 tick run:

```bash
lle_engine_run --dir <images with the B3 EEPROM> --runs 1 --ticks 12400 --keep-boot-ports --volume 127 \
  --keybed --note-on 12000:60:100 --note-off 12200:60 --dump-msgs kb1     # kbidle: --keybed, no events
python tools/lle_msg_compare.py --run kb1 --idle kbidle --capture docs/research/data/org-system-key1-pno1.script
```

PNO core 1, key down (EMPIRICAL, one run each):

| | MIDI, 1 key | Keybed, 1 key | MIDI, 8 keys | Keybed, 8 keys |
|---|---:|---:|---:|---:|
| Messages the keys add | 123 | 123 | 907 | 907 |
| Same word and value as the capture | 123 | 123 | 749 | 714 |
| Capture messages left, not periodic | 0 | 0 | 157 | 192 |
| Words only in the run | 0 | 0 | 9 | 9 |

Pressing the eight keys 1 tick apart drops both routes to about 270 equal values (271 MIDI, 267 keybed), and 4 ticks apart to 226 each: the values depend on the order in which the notes start, and simultaneous contacts are taken in scan order, not note order.

## 6. The Vox words of `tools/pno_full_pass.py`

C4 E4 G4 struck with the programs `Vox Like Me` and `Vintage Vox J3` (EMPIRICAL):

| Hand-made | The ARM sends |
|---|---|
| Weight 1.0 on oscillators `note - 24` (`DM(0x95E6A)`, `0x95E6E`, `0x95E71`) | Per footage weights of 0.1, 0.15, 0.2475, 0.25, 0.3475, 0.35, 0.495 on 19 to 24 words of `0x95E46..0x95EA5`. `Vox Like Me` includes `0x95E6A`, `0x95E6E` and `0x95E71` at 0.2475 |
| Level `DM(0x95B42)` = 1.0 | `0x3F1EB100` (about 0.62) at program recall, both programs |

The `note - 24` map is one footage of several; the unit weight and level are not what the firmware sends. The tool keeps its values so its committed comparisons stay comparable.

## Implications

- Key velocity, release and MIDI out of the keybed now come from firmware code in the harness.
- The keybed stays opt-in: with it off, boot and message digests are unchanged.

## Follow-ups

1. Decode the velocity law from the two transit times and measure the release law.
2. Run event 11 with an ADC model; it answers the `+0xA8` boot wait and the analog controls.
3. A hardware capture still decides the contact order, the transit times of a real key and the 96 kHz event (OQ52).
4. The 88 key and other boards.
