---
# ns4-xtrn
title: 'Close the Extern chapter gaps of the manual audit (p.46-47)'
status: in-progress
type: task
priority: normal
created_at: 2026-12-27T12:00:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-mnga
---

## Context
Rows `M46-*` and `M47-*` of `docs/manual-features.tsv`. Many predate the EXTERN chip, the CC VAL and PROGRAM dials and the standalone MIDI output port. Checking them found two gaps in the code: the layer fader never sent CC7 in the standalone or the plugin (only `process_block` polled it, both render through `render_frames`), and OCTAVE SHIFT does not move an Extern layer's notes (the field it reads is only written by tests).

## Higher Goal
Every behaviour of the Extern chapter works and has a test.

## Acceptance Criteria
- [x] Layer fader sends CC7 from every render path
- [x] A program load sends no CC7 for a layer with Send On Load off
- [x] Opt-in (`--extern-octave-shift`): the layer's OCTAVE SHIFT transposes the notes an Extern layer sends
- [x] Stale rows carry a real test citation
- [ ] Every remaining row closed (list below)

## Out of Scope
Per program Extern storage (bit positions unverified, left open by PR 1880). Synth chapter controls. MIDI chapter rows (p.54-56).

## Remaining rows
| Row | Status | Why |
|---|---|---|
| M46-05, M46-06, M47-04 | partial | Extern values are app settings; a program's Extern block is not decoded and its bit positions are unverified |
| M46-07 | hardware | Cabling |
| M46-10 | partial | Opt-in only (`--extern-octave-shift`): no firmware or LLE evidence to make it the default |
| M46-11 | partial | The manual gives no table of the shift range against the external range and zone |
| M46-14 | partial | The Synth bay SUS and PB chips act on all three layers; per layer chips are a Synth bay change (open PRs 1881, 1882, 1887, 1895, 1903 rework the bay) |
| M46-15 | missing | The Thru soft button is only drawn in a page figure; its function is not described |
| M47-10 | partial | The Extern arpeggiator stays opt-in (D1573): no firmware evidence to make it the default |
| M47-13 | partial | Echo Global To Extern Ch defaults On (hardware Off): keybed and MIDI In share one path in a plugin, so Off would silence Extern for played MIDI |

## Summary of Changes
- `engine/block.rs`: `extern_sync_volume` runs in every render pass.
- `engine/extern_out.rs`: opt-in `panel_octave` makes notes follow the layer's octave shift; a load without Send On Load records the new level without sending.
- Tests for the chip click, the standalone callback path, Gate mode and a powered off layer.
- Matrix and spec updated.

## Triage 2026-12-29

State at main `48c07c6b`: partial. M46 and M47 rows partial; M46-15 missing (#1974 decodes part, rows not updated).
