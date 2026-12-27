---
# ns4-pnv8
title: 'Piano pedal noise: opt-in voicing fitted to a Stage 4 video'
status: completed
type: task
priority: normal
created_at: 2026-12-26T00:00:00Z
updated_at: 2026-12-26T00:00:00Z
---

## Context

The owner asked whether the piano pedal noise can be closer to the real Stage 4 using a video he uploaded.

## Higher Goal

A pedal noise the owner can compare with the default and the Salamander voicing by ear.

## Acceptance Criteria

- [x] Third voicing fitted to the video: level against a note, spectrum, envelope of press, release and hard press
- [x] Opt-in; default renders unchanged
- [x] Tagged EMPIRICAL with the limits stated
- [x] Listening render: video, default, Salamander, fitted

## Out of Scope

Changing the default sound. Committing the video or its audio.

## Summary of Changes

`--video-pedal-noise` in piano/pedal_noise/video.rs, video_voice.rs and video_table.rs (four stereo sounds: partials with phase and noise bands over time), derived by tools/pedal_noise_fit.py, pedal_noise_model.py and pedal_noise_score.py; research note section 5; piano engine spec; D1763. PR #1763. The inaudibility bar is not met for the hard and soft presses, so it stays opt-in.
