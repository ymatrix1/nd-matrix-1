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
- [x] Default since D1763 (the owner approved after listening); `--classic-pedal-noise` restores the old sound
- [x] Tagged EMPIRICAL with the limits stated
- [x] Listening render: video, default, Salamander, fitted

## Out of Scope

Committing the video or its audio.

## Summary of Changes

The damper pedal noise fitted to Stage 4 videos (piano/pedal_noise/video.rs, video_voice.rs, video_table.rs: five stereo sounds), derived by tools/pedal_noise_fit.py and tools/pedal_noise_refine.py, is the default; `--classic-pedal-noise` restores the D1424 sound. Research note section 5; piano engine spec; D1763. PR #1763.
