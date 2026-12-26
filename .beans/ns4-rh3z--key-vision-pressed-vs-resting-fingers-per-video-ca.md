---
# ns4-rh3z
title: 'Key vision: pressed vs resting fingers, per-video calibration, MIDI-validated note detection'
status: in-progress
type: task
created_at: 2026-11-12T01:57:09Z
updated_at: 2026-12-26T03:00:00Z
parent: ns4-trkb
---

## Context
tools/key_vision.py finds fingertips over keys (candidate set, +-1 key, geometry measured by eye on one frame). tools/audio_notes.py is validated only on synthetic tones.

## Acceptance Criteria
- [x] Auto-calibrate keyboard edges per video
- [ ] Distinguish pressed from resting fingers (key shadow/brightness change)
- [ ] Validate note detection on a recording with known MIDI (render emulator, transcribe, compare)

## Out of Scope
Velocity estimation.

2026-12-26 sweep: left: criteria 2 and 3. The brightness press cue was negative ([video-key-detector](../docs/research/video-key-detector.md) s3) and `key_edge.py` stays offline (D1136); no known-MIDI validation of `audio_notes.py` on an emulator render is recorded.
