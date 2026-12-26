---
# ns4-fsm1
title: 'LLE oracle: sample layers with an octave shift play another pitch'
status: completed
type: task
priority: normal
created_at: 2026-12-22T12:00:00Z
updated_at: 2026-12-24T00:00:00Z
parent: ns4-lle1
---

## Context
[native-vs-lle-full-sound](../../docs/research/native-vs-lle-full-sound.md) (2026-12-22): for a SAMPLE layer with a non-zero octave the LLE does not play the pitch the program asks for, so 39 factory programs cannot be compared. `Upright Bass` (octave -1, note 60): native 131 Hz, LLE two octaves above with the fixed pitch entry, one with `--sy-pitch-link`. With effects off, the sample-only colour median is 5.6 dB at octave 0, 27.1 at negative and 11.3 at positive octaves. The largest effects-off colour gaps at octave 0 are Wind Section 1 (22.0 dB, stand-in sample), Stereo AnaStr II (17.5) and Mellotron Voices (11.3). EMPIRICAL; whether `sample_bind_at` picks the wrong zone is not checked.

2026-12-23 ([sample-pitch-census](../../docs/research/sample-pitch-census.md)): the ARM's zone words do follow the layer octave. One candidate cause by reading the code, not measured: `lle_engine_run/sample.rs` `feed_sy` puts the stroke of **note 60** in the ring (`ring_pcm(sample, NOTE, ..)`) whatever the key and octave, so another zone's recording plays at this zone's step.

## Higher Goal
A sample oracle that is right for every factory program.

## Acceptance Criteria
- [x] The cause of the pitch difference is shown on the images
- [x] A test binds a shifted layer and reads the expected pitch
- [x] The 39 programs are measured and the census rerun

## Out of Scope
Native sample engine changes.

## Summary of Changes
2026-12-24: the cause is the harness feed ([sample-pitch-census](../../docs/research/sample-pitch-census.md) section 10): the SY ring held the stroke of note 60, and only voice 0 was fed. Every voice now takes the stroke of the zone word the ARM wrote (`PcmFeed::with_zones`, `lle_engine_run/sample.rs`). The 39 programs: median colour gap with effects off 14.2 to 7.4 dB. The other 73 sample programs: 43 byte identical, the 30 changed 12.8 to 6.0 dB. Left open: one stand-in sample per program, no loops.
