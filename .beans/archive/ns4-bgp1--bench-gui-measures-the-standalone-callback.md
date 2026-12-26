---
# ns4-bgp1
title: 'Bench: --gui measures the standalone callback path; block length and late blocks (#691)'
status: completed
type: task
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-23T00:00:00Z
parent: ns4-xc5n
---

## Context
`ns4 bench --gui` rendered in blocks but on one core, so it did not show what the app does with its workers. `ns4 bench` had a fixed 128 frame block and no late block count; measuring needed temporary patches.

## Higher Goal
Small block and worker measurements (#691) reproducible from `main`.

## Acceptance Criteria
- [x] `ns4 bench --gui` runs the engine calls of the standalone callback with the app's worker setting
- [x] `--fx-workers` and `--paced` on `--gui`; `--frames` on `ns4 bench`; late blocks in both reports
- [x] Default output hashes equal `main`

## Out of Scope
- The 32 frame threshold, engine changes
- Thread boost, device and command queue in the bench

## Summary of Changes
`bench_gui.rs` (`callback_block`, pool, pacing), `bench_cli.rs` (moved out of `bin/ns4.rs` and `bench.rs`), `bench_gui_chord.rs`, `bench_gui_reload.rs` renders the same path. Specs gui-audio and fx-worker-pool.
