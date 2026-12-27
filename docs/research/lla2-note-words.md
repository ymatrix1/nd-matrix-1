# The DSP words of a MIDI key against the Python captures (`ns4-lla2`)

- **Checked:** 2026-12-27
- **Sources (local, never committed):** OS v1.66 images, program `B3 Chords n Solo` of the factory bank in a `tools/make_program_eeprom.py -` EEPROM, `lle_engine_run` at `main` `126678aa`. Committed captures `data/org-system-key1-pno1.script` and `org-system-key8-pno1.script` ([org-system-run](org-system-run.md) s2).
- **Question:** A UART2 NoteOn sent 42 messages in the Rust engine against 126 (one key) and 907 (eight keys) in the Python harness. Do they agree once the program is the same?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Answer

Yes. The difference was the program in the store. The engine run of [keybed-link](keybed-link.md) had a program whose organ sections were not enabled; with the captured program the key writes PNO core 1. That confirms the cause [keybed-link](keybed-link.md) had marked ASSUMED.

Runs of 12,080 ticks, keys on at 12,000 and off at 12,040 (velocity 100, the capture's 40 tick hold), and one run without a key:

```bash
lle_engine_run --dir <images with the B3 EEPROM> --runs 1 --ticks 12080 --keep-boot-ports --volume 127 \
  --note-on 12000:60:100 --note-off 12040:60 --dump-msgs key1     # idle: no events; key8: notes 60 62 64 65 67 69 71 72
python tools/lle_msg_compare.py --run key1 --idle idle --capture docs/research/data/org-system-key1-pno1.script
```

| PNO core 1, key down | 1 key | 8 keys | Tag |
|---|---:|---:|---|
| Messages the key adds | 123 | 907 | EMPIRICAL (one run each) |
| Capture messages | 126 | 907 | |
| Same word and value | 123 | 749 | |
| Left in the capture: periodic writes | 3 | 1 | |
| Left in the capture: other | 0 | 157 | |
| Words only in the engine run | 0 | 9 (`0x9550E..0x95516`, `0x955A4`, `0xB425E..0xB4262`) | |

- **One key:** identical in word and value. The three remaining capture messages (`0xB2F25`, `0xB2F26`, `0xB2FA1`) are written every 228 passes with no key pressed.
- **Key up, one key:** 59 messages in both.
- **Eight keys:** same count and every capture word appears. 157 messages carry another value, and nine words are only in the engine run. The values that differ are pointers into `0xB34xx` and `0xB35xx` and small signed integers. ASSUMED: per voice state that depends on which voice each of the eight keys took; not decoded.
- PNO core 1 puts out signal after the key (peak 0.153 for one key, 0.453 for eight).

## 2. What this does not settle

- The keybed itself (packet format, velocity source) is still not found ([keybed-link](keybed-link.md)); the key here goes through the MIDI parser.
- The Vox weight map and level words of `tools/pno_full_pass.py` are not compared: this is the B3 program.

## Implications

- A note-on in the engine sends the organ words the firmware sends in the Python harness. A silent organ key in the engine is a program or routing question, not a missing sender.

## Follow-ups

1. Decode which voice record each of the eight keys takes, to explain the 157 values.
2. The same comparison with a Vox program, for the weight map of `pno_full_pass.py`.
