# Close Mic on the firmware Leslie path

- **Checked:** 2026-12-26
- **Sources (local, never committed):** OS v1.66 (`bank0_CODE`, `bank0_SRAM`, PNO core 1 image, the boot log of `tools/arm_bulk_tables.py capture`), the `sharc-fx` oracle, and one hardware recording: a public comparison of the Stage 4 internal rotary with a Neo Ventilator (youtube `ox_S2vsMY3c`). Numbers only.
- **Question:** `--leslie firmware` rendered the same audio with Close Mic on and off. What does the firmware do?

Tags follow `.agents/rules/provenance-in-code.md`.

## Findings

| Item | Result | Tag |
|---|---|---|
| ARM writes | `Edt_OrgCom_kLeslieMicDistance_revB` (`0xE0`, Q16 value cell) sends the `f32` value 0.0 or 1.0 to PNO core 1 `DM 0xB2F8A` (organ client 3) and `0xB2F8B` (client 9). Both words are inside the Leslie processor's windows; boot value 0.0. An earlier sweep with a plain integer cell saw 0.0 for both values | VERIFIED (`tools/arm_leslie_mic.py`) |
| Port | `FwLeslie::set_close_mic` stores the two words; the organ layer passes `rotary_close_mic` | VERIFIED (code) |
| Port against the processor | With both words 1.0, 2,000 calls on the golden noise are word for word equal to the oracle (`close_mic_matches_the_oracle_for_2000_calls`); the typed and tagged ports keep equal state | VERIFIED |
| Which value is Close | 1.0. The edit's value 1 is taken as the menu's "on", and the recording agrees (below) | EMPIRICAL |
| `Edt_Sys_kLeslieMicDistance_revA` (`0x95`) | no message from the organ clients in this run | VERIFIED (negative) |

## Recording against the port, Close minus Normal

Same held chord (C2 C3 G5 A#5 C6 E6), no chorus, no drive, flat EQ, slow window 7.0 to 12.4 s of each chapter. Port: `--leslie firmware` with `NS4_LESLIE_TAIL`. The registrations are 888000000 / 888888888. One recording, lossy codec: compare the direction and size, not the decimals.

| Measure | Recording | Port |
|---|---|---|
| Energy above 800 Hz over below, dB | -1.6 / -1.7 | -2.7 / -2.4 |
| 1 to 8 kHz envelope depth, dB | +1.8 / +2.6 | +2.7 / +2.2 |
| AM depth of the 932 Hz partial, dB | +3.8 / +3.3 | +3.5 / +3.5 |
| AM depth of the 1318 Hz partial, dB | +2.4 / +2.6 | +1.1 / +1.1 |
| Left to right correlation | +0.08 / +0.08 | +0.12 / +0.13 |

## Implications

- `--leslie firmware` now follows the Close Mic setting. The default engine and `render_hash` do not change.

## Follow-ups

- A program file does not import Close Mic into `rotary_close_mic`: the stored bit is not decoded.
