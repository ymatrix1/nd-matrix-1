---
# ns4-fg25
title: '`.npno`: several header tables, stroke fields, the long name and variant label are not read'
status: in-progress
type: task
priority: normal
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T16:36:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): tables at 0x338, 0x448..0x5CC and 0x679 (up to 294 programs), stroke record +0x2C..0x3A; name 0x68 and label 0x88 never shown.

## Higher Goal
Every stored field has a known meaning; the app shows the full sound name.

## Acceptance Criteria
- [ ] Tables traced to firmware readers (CNSP validator traced at `0xC00B95E4` / `0xC00B9C9C..0xC00B9DB8`; tables at `0x338`, `0x448..0x5CC`, `0x679..0x727` and stroke fields `+0x2C..+0x3A` still open)
- [x] Name (`0x68..0x88`) and variant label (`0x88..0xA8`) parsed and shown (CLI `ns4 inspect`; GUI OLED row unchanged to avoid layout churn)

## Out of Scope
Loop region (ns4-zf7l).

## Summary of Changes
- Added `NpnoInstrument::variant_label` (`0x88..0xA8`, NUL-trimmed ASCII) and `NpnoInstrument::full_display_name()` in `crates/nord-core/src/cbin/piano_sample.rs`.
- Updated `test_parse_npno_header_and_tables` and added `test_full_display_name_fallbacks` to cover `variant_label` and `full_display_name()`.
- Updated `ns4 inspect` output in `crates/nord-core/src/bin/ns4.rs` to print `Variant Label` and `Display Name` alongside `Long Name`, with a unit test covering the new lines.
- Updated `docs/specs/cbin-and-presets.md` section 5.2 with the `0x88..0xA8` label, OS v1.66 ARM `CNSP` validator (`0xC00B95E4`, `0xC00B9C9C..0xC00B9DB8`), header copy map (`0xC00B8D10`, `0xC00B8650..0xC00B8808` -> `sound_obj + 0x5EA2..0x641E`, `0xAA..0xB5` -> `+0x5F07..0x5F12`, `0xB6` skipped, `0xB7`, `0x5CC` [gated at `0xC00B28D8`, `0` in all 38 factory files], `0x5CD`), format version `0x464` gate (`0xC00B90D8`, `0xC00B87B0`; all 38 factory files have `0x464` at `0x42`), 10-table 128-entry copy loop (`0xC00B8814..0xC00B888C`), and `0x76`-byte stroke record swap ranges (`0xC00B5034..0xC00B5498`: includes `+0x2C..0x2D`, `+0x34..0x35`, and `+0x36..0x71`, leaving `+0x32..0x33` unswapped among those named).
- Added `tools/npno_field_audit.py` and `tools/tests/test_npno_field_audit.py` verifying the `0x464` literal and factory census counts (with provenance tags in spec and source).

## Triage 2026-12-29

State at main `d8a26f510`: `long_name` and `variant_label` parsed and displayed in `ns4 inspect`; header copy map, `0x464` version gate, all 10 128-entry table copies, `0x5CC` boolean gate, and stroke byte-swap ranges (`+0x00..+0x71`, `+0x32..0x33` untouched among named) traced on ARM. Factory census of all 38 `.npno` files (`tools/npno_field_audit.py`) shows `0x679..0x727` is inside the already-parsed `key_counts` table (`0x064E..0x074E`, low bytes of keys `21..=108`), `0x338 == 0x54C` bit-exact in 38/38 files, `0x448` holds only `{0, 127, 128}`, and `0x4C9` is nonzero in 38/38 (acoustics `80..20` to `70..10`, Clavinet/Harpsi/`EP4`/`EP5`/`EP6` flat `30`, `Ballad EP1` `80..20`, `EP1 Deep Timbre` `27..50`, `Wurlitzer 1` `30..60`). OS v1.66 ARM LLE ablation on `White Grand XL 6.3.npno` (MIDI 60 vel 100) produced 0 select diffs and 0 audio-parameter value diffs for `0x338+0x54C=0`, `0x448=0`, and `0x4C9=20` both on a normal note-on + note-off (9 select + 584 key messages) and with String Res + sustain pedal CC64=127 (225 key messages; only SHARC voice-slot pointer addresses rotated). Soft Release was not separately toggled.
